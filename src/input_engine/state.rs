//! Thread-safe controller state for GUI and aggregation.

use parking_lot::RwLock;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerSide {
    #[default]
    Unknown,
    Left,
    Right,
}

/// Decoded axis value in normalized range [-1.0, 1.0] or [0.0, 1.0] for triggers.
#[derive(Debug, Clone, Default)]
pub struct AxisState {
    pub x: f32,
    pub y: f32,
    pub value: f32,
}

/// Button bitmask or individual buttons.
#[derive(Debug, Clone, Default)]
pub struct ButtonState {
    pub bits: u32,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ControllerState {
    pub side: ControllerSide,
    pub left_stick: AxisState,
    pub right_stick: AxisState,
    pub triggers: (f32, f32),
    pub buttons: ButtonState,
    pub hat_switch: u8,
    pub raw_report: Vec<u8>,
    pub last_report_ts: Option<Instant>,
    pub report_count: u64,
}

pub type SharedControllerState = Arc<RwLock<ControllerState>>;
