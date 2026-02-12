//! Classify HID signals: buttons, axes, triggers, hat, trackpad, gyro, accelerometer, vendor.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SignalKind {
    Button,
    Axis,
    Trigger,
    HatSwitch,
    Digitizer,
    Gyro,
    Accelerometer,
    Sensor,
    Vendor,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClassifiedInput {
    pub name: String,
    pub kind: SignalKind,
    pub usage_page: u16,
    pub usage: u16,
    pub value: Option<i32>,
    pub values: Option<Vec<u32>>,
}

impl ClassifiedInput {
    pub fn button(name: String, usage_page: u16, usage: u16, pressed: bool) -> Self {
        Self {
            name,
            kind: SignalKind::Button,
            usage_page,
            usage,
            value: Some(if pressed { 1 } else { 0 }),
            values: None,
        }
    }
    pub fn axis(name: String, usage_page: u16, usage: u16, value: i32) -> Self {
        Self {
            name,
            kind: SignalKind::Axis,
            usage_page,
            usage,
            value: Some(value),
            values: None,
        }
    }
}
