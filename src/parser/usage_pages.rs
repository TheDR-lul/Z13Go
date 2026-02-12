//! HID Usage Page classification (0x01 Generic Desktop, 0x09 Button, 0x0D Digitizer, etc.).

/// Known usage page identifiers.
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsagePageKind {
    GenericDesktop = 0x01,
    Simulation = 0x02,
    VR = 0x03,
    Sport = 0x04,
    Game = 0x05,
    Keyboard = 0x07,
    LED = 0x08,
    Button = 0x09,
    Ordinal = 0x0A,
    Telephony = 0x0B,
    Consumer = 0x0C,
    Digitizer = 0x0D,
    PID = 0x0F,
    Unicode = 0x10,
    Sensor = 0x20,
    Medical = 0x40,
    Monitor = 0x80,
    Power = 0x84,
    Vendor(u16),
}

pub fn classify_usage_page(page: u16) -> UsagePageKind {
    match page {
        0x01 => UsagePageKind::GenericDesktop,
        0x02 => UsagePageKind::Simulation,
        0x03 => UsagePageKind::VR,
        0x04 => UsagePageKind::Sport,
        0x05 => UsagePageKind::Game,
        0x07 => UsagePageKind::Keyboard,
        0x08 => UsagePageKind::LED,
        0x09 => UsagePageKind::Button,
        0x0A => UsagePageKind::Ordinal,
        0x0B => UsagePageKind::Telephony,
        0x0C => UsagePageKind::Consumer,
        0x0D => UsagePageKind::Digitizer,
        0x0F => UsagePageKind::PID,
        0x10 => UsagePageKind::Unicode,
        0x20 => UsagePageKind::Sensor,
        0x40 => UsagePageKind::Medical,
        0x80 => UsagePageKind::Monitor,
        0x84 => UsagePageKind::Power,
        other => UsagePageKind::Vendor(other),
    }
}

/// Axis logical min/max from HID descriptor (for normalization).
#[derive(Debug, Clone)]
pub struct AxisRange {
    pub logical_min: i32,
    pub logical_max: i32,
}

pub fn axis_range(logical_min: i32, logical_max: i32) -> AxisRange {
    AxisRange {
        logical_min,
        logical_max,
    }
}
