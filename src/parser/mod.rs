//! HID report descriptor parser and usage classification.

mod classifier;
mod descriptor_parser;
mod usage_pages;

pub use classifier::{ClassifiedInput, SignalKind};
pub use descriptor_parser::{ParsedDescriptor, ParsedReport};
pub use usage_pages::{axis_range, classify_usage_page, UsagePageKind};
pub use hidreport::ReportDescriptor;
