//! Windows.Gaming.Input (WGI) controller reading.
//! Provides access to full controller data including analog triggers,
//! which are not available through the XInput Joy-Con translation layer.

pub mod reader;

pub use reader::WgiReader;
