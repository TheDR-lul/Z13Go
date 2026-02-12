//! Map Left + Right controller to XInput state; profiles; gyro mouse.

mod gyro_mouse;
mod mapper;
mod profiles;
pub mod remap;

pub use gyro_mouse::GyroMouse;
pub use mapper::{aggregate, XInputState};
pub use profiles::{load_profile, MappingProfile};

/// State produced by aggregation (for ViGEm and GUI).
#[derive(Debug, Default, Clone)]
pub struct AggregatorState {
    pub xinput: XInputState,
    pub left_connected: bool,
    pub right_connected: bool,
}
