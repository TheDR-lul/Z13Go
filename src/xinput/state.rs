//! XInput controller state and assignment tracking.

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;

/// Which physical controller this slot represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerAssignment {
    Unassigned,
    Left,
    Right,
}

impl Default for ControllerAssignment {
    fn default() -> Self {
        Self::Unassigned
    }
}

/// Tracks which axes/buttons have actually been used (non-zero).
#[derive(Debug, Clone, Default)]
pub struct DetectedCapabilities {
    pub left_stick_active: bool,
    pub right_stick_active: bool,
    pub left_trigger_active: bool,
    pub right_trigger_active: bool,
    pub buttons_ever_seen: u16,
    // Min/max ranges for axis detection
    pub lx_min: i16, pub lx_max: i16,
    pub ly_min: i16, pub ly_max: i16,
    pub rx_min: i16, pub rx_max: i16,
    pub ry_min: i16, pub ry_max: i16,
    pub lt_max: u8,
    pub rt_max: u8,
}

impl DetectedCapabilities {
    const AXIS_THRESHOLD: i32 = 4000;

    /// Update detection based on current input.
    pub fn observe(&mut self, state: &XInputControllerState) {
        self.lx_min = self.lx_min.min(state.left_stick_x);
        self.lx_max = self.lx_max.max(state.left_stick_x);
        self.ly_min = self.ly_min.min(state.left_stick_y);
        self.ly_max = self.ly_max.max(state.left_stick_y);
        self.rx_min = self.rx_min.min(state.right_stick_x);
        self.rx_max = self.rx_max.max(state.right_stick_x);
        self.ry_min = self.ry_min.min(state.right_stick_y);
        self.ry_max = self.ry_max.max(state.right_stick_y);
        self.lt_max = self.lt_max.max(state.left_trigger);
        self.rt_max = self.rt_max.max(state.right_trigger);
        self.buttons_ever_seen |= state.buttons;

        let lx_range = (self.lx_max as i32 - self.lx_min as i32).abs();
        let ly_range = (self.ly_max as i32 - self.ly_min as i32).abs();
        if lx_range > Self::AXIS_THRESHOLD || ly_range > Self::AXIS_THRESHOLD {
            self.left_stick_active = true;
        }

        let rx_range = (self.rx_max as i32 - self.rx_min as i32).abs();
        let ry_range = (self.ry_max as i32 - self.ry_min as i32).abs();
        if rx_range > Self::AXIS_THRESHOLD || ry_range > Self::AXIS_THRESHOLD {
            self.right_stick_active = true;
        }

        if self.lt_max > 10 { self.left_trigger_active = true; }
        if self.rt_max > 10 { self.right_trigger_active = true; }
    }

    /// Note: auto-detection by button patterns is NOT possible for Legion Go 2.
    /// Both controllers remap all physical buttons to the same XInput layout
    /// (D-pad becomes ABXY, LB becomes RB, etc). Assignment must be manual.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.left_stick_active { parts.push("Stick"); }
        if self.left_trigger_active { parts.push("LT"); }
        if self.right_trigger_active { parts.push("RT"); }
        if self.buttons_ever_seen != 0 {
            parts.push("Buttons");
        }
        if parts.is_empty() {
            "No input yet".to_string()
        } else {
            parts.join(", ")
        }
    }

    /// Reset detection data.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Decoded XInput state for one controller slot.
#[derive(Debug, Clone)]
pub struct XInputControllerState {
    pub slot: u32,
    pub connected: bool,
    pub assignment: ControllerAssignment,
    /// Previous assignment — used for auto-reassign on reconnect
    pub prev_assignment: ControllerAssignment,

    // Sticks: raw i16 range [-32768, 32767]
    pub left_stick_x: i16,
    pub left_stick_y: i16,
    pub right_stick_x: i16,
    pub right_stick_y: i16,

    // Triggers: 0-255
    pub left_trigger: u8,
    pub right_trigger: u8,

    // Buttons bitmask
    pub buttons: u16,

    // Decoded button names for display
    pub pressed_buttons: Vec<&'static str>,

    // Stats
    pub packet_number: u32,
    pub last_update: Option<Instant>,
    pub update_count: u64,
    pub last_disconnect: Option<Instant>,
    pub disconnect_count: u32,

    // For normalized output
    pub left_stick_x_norm: f32,  // [-1.0, 1.0]
    pub left_stick_y_norm: f32,
    pub right_stick_x_norm: f32,
    pub right_stick_y_norm: f32,
    pub left_trigger_norm: f32,  // [0.0, 1.0]
    pub right_trigger_norm: f32,

    // Auto-detected capabilities
    pub detected: DetectedCapabilities,
}

impl Default for XInputControllerState {
    fn default() -> Self {
        Self {
            slot: 0,
            connected: false,
            assignment: ControllerAssignment::Unassigned,
            prev_assignment: ControllerAssignment::Unassigned,
            left_stick_x: 0,
            left_stick_y: 0,
            right_stick_x: 0,
            right_stick_y: 0,
            left_trigger: 0,
            right_trigger: 0,
            buttons: 0,
            pressed_buttons: Vec::new(),
            packet_number: 0,
            last_update: None,
            update_count: 0,
            last_disconnect: None,
            disconnect_count: 0,
            left_stick_x_norm: 0.0,
            left_stick_y_norm: 0.0,
            right_stick_x_norm: 0.0,
            right_stick_y_norm: 0.0,
            left_trigger_norm: 0.0,
            right_trigger_norm: 0.0,
            detected: DetectedCapabilities::default(),
        }
    }
}

impl XInputControllerState {
    pub fn new(slot: u32) -> Self {
        Self {
            slot,
            ..Default::default()
        }
    }

    /// Any stick/trigger/button activity (non-neutral)?
    pub fn has_activity(&self) -> bool {
        self.left_stick_x.abs() > 4000
            || self.left_stick_y.abs() > 4000
            || self.right_stick_x.abs() > 4000
            || self.right_stick_y.abs() > 4000
            || self.left_trigger > 10
            || self.right_trigger > 10
            || self.buttons != 0
    }
}

pub type SharedXInputState = Arc<RwLock<XInputControllerState>>;
