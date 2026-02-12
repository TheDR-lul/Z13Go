//! HID device discovery via Win32 SetupDi and hidapi.
//! Supports both USB HID (VID_xxxx&PID_xxxx) and Bluetooth Classic HID paths.

use crate::hid_layer::types::{is_legion_device, BluetoothType, ControllerSide, DeviceInfo};
use anyhow::{Context, Result};
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID;

#[repr(C)]
struct DetailBuffer {
    cb_size: u32,
    device_path: [u16; 259],
}

/// Enumerate ALL active HID devices.
/// Returns device path and basic info; filter by VID/PID happens after.
pub fn enumerate_hid_devices(legion_only: bool) -> Result<Vec<DeviceInfo>> {
    let mut devices = Vec::new();
    unsafe {
        let hid_guid = GUID_DEVINTERFACE_HID;
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_DEVICEINTERFACE | DIGCF_PRESENT,
        )
        .context("SetupDiGetClassDevsW")?;

        if dev_info.is_invalid() {
            return Ok(devices);
        }

        let mut index = 0u32;
        loop {
            let mut iface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };

            if SetupDiEnumDeviceInterfaces(
                dev_info,
                None,
                std::ptr::addr_of!(hid_guid),
                index,
                &mut iface,
            )
            .is_err()
            {
                break;
            }
            index += 1;

            let required = std::mem::size_of::<DetailBuffer>() as u32;
            let mut detail = DetailBuffer {
                cb_size: std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32,
                device_path: [0; 259],
            };
            let mut dev_info_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            let mut req_size: u32 = 0;

            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface,
                Some(&mut detail as *mut _ as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W),
                required,
                Some(&mut req_size),
                Some(&mut dev_info_data),
            )
            .is_err()
            {
                continue;
            }

            let path_len = detail
                .device_path
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(259);
            let path = String::from_utf16_lossy(&detail.device_path[..path_len]);
            if path.is_empty() {
                continue;
            }

            let (vid, pid) = parse_vid_pid_from_path(&path);
            if legion_only && !is_legion_device(vid, pid) {
                continue;
            }

            let transport = if path.to_uppercase().contains("BTHENUM")
                || path.to_uppercase().contains("{00001124")
            {
                BluetoothType::Classic
            } else if path.to_uppercase().contains("BTHLE") {
                BluetoothType::Ble
            } else {
                BluetoothType::Unknown
            };

            devices.push(DeviceInfo {
                path: path.to_string(),
                vendor_id: vid,
                product_id: pid,
                serial_number: None,
                product_string: None,
                manufacturer_string: None,
                transport,
                side: ControllerSide::Unknown,
                instance_id: String::new(),
            });
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    Ok(devices)
}

/// Also discover via hidapi which provides serial, product string etc.
pub fn enumerate_hidapi_devices(legion_only: bool) -> Result<Vec<DeviceInfo>> {
    let api = hidapi::HidApi::new().context("hidapi init")?;
    let mut devices = Vec::new();
    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        if legion_only && !is_legion_device(vid, pid) {
            continue;
        }
        let path_str = info.path().to_string_lossy().to_string();
        let transport = if path_str.to_uppercase().contains("BTHENUM")
            || path_str.to_uppercase().contains("{00001124")
        {
            BluetoothType::Classic
        } else if path_str.to_uppercase().contains("BTHLE") {
            BluetoothType::Ble
        } else {
            BluetoothType::Unknown
        };
        devices.push(DeviceInfo {
            path: path_str,
            vendor_id: vid,
            product_id: pid,
            serial_number: info.serial_number().map(|s| s.to_string()),
            product_string: info.product_string().map(|s| s.to_string()),
            manufacturer_string: info.manufacturer_string().map(|s| s.to_string()),
            transport,
            side: ControllerSide::Unknown,
            instance_id: String::new(),
        });
    }
    Ok(devices)
}

/// Parse VID and PID from device path.
/// Handles USB format: `VID_xxxx&PID_xxxx`
/// and Bluetooth format: `VID&0002xxxx_PID&xxxx` or `VID_xxxx&PID_xxxx`
fn parse_vid_pid_from_path(path: &str) -> (u16, u16) {
    let path_upper = path.to_uppercase();
    let mut vid = 0u16;
    let mut pid = 0u16;

    // Standard USB: VID_xxxx
    if let Some(i) = path_upper.find("VID_") {
        let start = i + 4;
        let end = (start + 4).min(path_upper.len());
        if end > start {
            let _ = u16::from_str_radix(&path_upper[start..end], 16).map(|v| vid = v);
        }
    }
    // Bluetooth: VID&0002xxxx -- extract last 4 hex chars
    if vid == 0 {
        if let Some(i) = path_upper.find("VID&") {
            let start = i + 4;
            // Find the next underscore or end
            let chunk_end = path_upper[start..]
                .find('_')
                .map(|j| start + j)
                .unwrap_or(path_upper.len());
            if chunk_end >= start + 4 {
                let hex_part = &path_upper[chunk_end - 4..chunk_end];
                let _ = u16::from_str_radix(hex_part, 16).map(|v| vid = v);
            }
        }
    }

    // Standard USB: PID_xxxx
    if let Some(i) = path_upper.find("PID_") {
        let start = i + 4;
        let end = (start + 4).min(path_upper.len());
        if end > start {
            let _ = u16::from_str_radix(&path_upper[start..end], 16).map(|p| pid = p);
        }
    }
    // Bluetooth: PID&xxxx
    if pid == 0 {
        if let Some(i) = path_upper.find("PID&") {
            let start = i + 4;
            let chunk_end = path_upper[start..]
                .find(&['_', '\\', '&'][..])
                .map(|j| start + j)
                .unwrap_or(path_upper.len());
            if chunk_end >= start + 4 {
                let hex_part = &path_upper[chunk_end - 4..chunk_end];
                let _ = u16::from_str_radix(hex_part, 16).map(|p| pid = p);
            }
        }
    }

    (vid, pid)
}

/// Open HID device by device path using hidapi.
pub fn open_device_by_path(
    api: &hidapi::HidApi,
    path: &str,
) -> Result<hidapi::HidDevice> {
    let path_c = std::ffi::CString::new(path).context("CString::new")?;
    let device = api.open_path(path_c.as_c_str()).context("hidapi open_path")?;
    Ok(device)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_usb_path() {
        let path = r"\\?\hid#vid_17ef&pid_6182#7&12345&0&0000#{...}";
        let (vid, pid) = parse_vid_pid_from_path(path);
        assert_eq!(vid, 0x17EF);
        assert_eq!(pid, 0x6182);
    }

    #[test]
    fn test_parse_bluetooth_path() {
        let path = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}&vid_045e&pid_02e0&ig_00#a&2d995bd4&2&0000#{...}";
        let (vid, pid) = parse_vid_pid_from_path(path);
        assert_eq!(vid, 0x045E);
        assert_eq!(pid, 0x02E0);
    }
}
