//! HID layer types: device info, report data, constants.

/// Lenovo vendor ID (Legion Go controllers via USB).
pub const HID_LEGION_VID: u16 = 0x17EF;

/// Microsoft vendor ID (Legion Go controllers present as Xbox in XInput mode).
pub const HID_XBOX_VID: u16 = 0x045E;

/// Nintendo vendor ID (Joy-Con mode — Legion Go 2 detected as Joy-Con by Windows).
pub const HID_NINTENDO_VID: u16 = 0x057E;

/// Known product IDs for Legion Go controllers.
/// - 0x6182: Legion Go 1 (USB)
/// - 0x02E0: Xbox-compatible Bluetooth HID (Legion Go 2 in XInput mode)
pub const HID_LEGION_PIDS: &[u16] = &[0x6182, 0x02E0];

/// Nintendo Joy-Con product IDs (controllers may present as these).
/// - 0x2006: Joy-Con (L)
/// - 0x2007: Joy-Con (R)
/// - 0x2009: Pro Controller
pub const HID_JOYCON_PIDS: &[u16] = &[0x2006, 0x2007, 0x2009];

/// All VID/PID pairs that could be a Legion Go controller.
pub const KNOWN_LEGION_IDS: &[(u16, u16)] = &[
    (0x17EF, 0x6182), // Legion Go 1 USB
    (0x045E, 0x02E0), // Legion Go 2 Bluetooth XInput
    (0x057E, 0x2006), // Nintendo Joy-Con (L) — Legion Go 2 in Joy-Con mode
    (0x057E, 0x2007), // Nintendo Joy-Con (R) — Legion Go 2 in Joy-Con mode
    (0x057E, 0x2009), // Nintendo Pro Controller
];

/// Returns true if this VID/PID is a known Legion Go controller.
pub fn is_legion_device(vid: u16, pid: u16) -> bool {
    KNOWN_LEGION_IDS.iter().any(|&(v, p)| v == vid && p == pid)
}

/// Returns true if this VID/PID looks like a gamepad (known VIDs).
pub fn is_gamepad_vid(vid: u16) -> bool {
    matches!(vid, 0x17EF | 0x045E | 0x057E)
}

/// Bluetooth transport: Classic vs BLE (when detectable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BluetoothType {
    Unknown,
    Classic,
    Ble,
}

/// Identified controller side (for identical VID/PID).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerSide {
    Unknown,
    Left,
    Right,
}

/// Device info from discovery (path, VID, PID, serial, transport).
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub product_string: Option<String>,
    pub manufacturer_string: Option<String>,
    pub transport: BluetoothType,
    pub side: ControllerSide,
    pub instance_id: String,
}

/// Raw input report with timestamp.
#[derive(Debug, Clone)]
pub struct ReportData {
    pub report_id: u8,
    pub data: Vec<u8>,
    pub timestamp: std::time::Instant,
}
