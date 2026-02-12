//! HID device discovery, descriptor extraction, and report reading.

mod descriptor;
mod discovery;
mod reader;
pub mod types;

pub use descriptor::get_report_descriptor;
pub use discovery::{enumerate_hid_devices, enumerate_hidapi_devices, open_device_by_path};
pub use reader::HidReportReader;
pub use types::{DeviceInfo, ReportData, HID_LEGION_VID};
pub use hidapi::HidDevice;
