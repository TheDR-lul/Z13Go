//! ViGEmBus Xbox 360 virtual controller.

mod vigem;

pub use vigem::{connect_vigem, VigemTarget};
pub use vigem_client::Xbox360Wired;
