//! Map left controller -> LStick/Dpad/LB/LT, right -> RStick/ABXY/RB/RT.

use crate::input_engine::ControllerState;
use crate::aggregation::profiles::MappingProfile;

/// XInput-style state: sticks -1..1, triggers 0..1, buttons bitmask.
#[derive(Debug, Default, Clone)]
pub struct XInputState {
    pub left_stick_x: i16,
    pub left_stick_y: i16,
    pub right_stick_x: i16,
    pub right_stick_y: i16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub buttons: u16,
}

fn f32_to_i16(v: f32) -> i16 {
    let clamped = v.clamp(-1.0, 1.0);
    if clamped >= 0.0 {
        (clamped * i16::MAX as f32) as i16
    } else {
        (clamped * -(i16::MIN as i32) as f32) as i16
    }
}

fn f32_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0) as u8
}

/// Merge left and right controller states into one XInput state using profile.
pub fn aggregate(
    left: Option<&ControllerState>,
    right: Option<&ControllerState>,
    profile: &MappingProfile,
) -> XInputState {
    let mut out = XInputState::default();
    if let Some(l) = left {
        out.left_stick_x = f32_to_i16(l.left_stick.x);
        out.left_stick_y = f32_to_i16(-l.left_stick.y);
        out.left_trigger = f32_to_u8(l.triggers.0);
        out.buttons |= (l.buttons.bits as u16) << 0;
    }
    if let Some(r) = right {
        out.right_stick_x = f32_to_i16(r.right_stick.x);
        out.right_stick_y = f32_to_i16(-r.right_stick.y);
        out.right_trigger = f32_to_u8(r.triggers.1);
        out.buttons |= (r.buttons.bits as u16) << 8;
    }
    out
}
