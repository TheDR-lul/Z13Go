//! XInput-based controller reading.
//! Legion Go 2 controllers present as Xbox BT gamepads,
//! so XInput API is the primary way to read them (raw HID is locked by XInput driver).

pub mod reader;
pub mod state;

pub use reader::{XInputReader, XInputSlotInfo};
pub use state::{XInputControllerState, SharedXInputState, ControllerAssignment};
