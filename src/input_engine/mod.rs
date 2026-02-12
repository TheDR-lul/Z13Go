//! Real-time polling, thread-safe state, calibration.

pub mod calibration;
mod poller;
pub mod state;

pub use calibration::{apply_deadzone, AxisCalibration};
pub use poller::{start_poller, PollerHandle};
pub use state::{ControllerState, ControllerSide, SharedControllerState};
pub use state::ControllerSide as InputControllerSide;
