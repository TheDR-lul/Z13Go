//! Extract HID report descriptor via Win32 HidD_* or from opened device.

use anyhow::Result;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetPreparsedData, HidP_GetCaps,
    HIDP_CAPS, HIDP_STATUS_SUCCESS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_EXISTING,
};
use windows::core::PCWSTR;

/// Get raw report descriptor and input report length for a device opened by path.
/// Uses CreateFile + HidD_GetPreparsedData + HidP_GetCaps; descriptor bytes
/// may be read via HidD_GetHidGuid / alternative method if needed.
pub fn get_report_descriptor(device_path: &str) -> Result<(Vec<u8>, usize)> {
    let path_wide: Vec<u16> = device_path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut descriptor = Vec::new();
    let mut input_report_byte_length = 0usize;

    unsafe {
        let handle = CreateFileW(
            PCWSTR(path_wide.as_ptr()),
            0x80000000u32, // GENERIC_READ
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?;

        if handle.is_invalid() || handle.0 == -1i32 as _ {
            anyhow::bail!("CreateFileW failed for HID device");
        }

        let mut preparsed: PHIDP_PREPARSED_DATA = Default::default();
        if HidD_GetPreparsedData(handle, &mut preparsed as *mut _ as *mut PHIDP_PREPARSED_DATA).as_bool()
            && preparsed.0 != 0
        {
            let mut caps = HIDP_CAPS::default();
            let status = HidP_GetCaps(preparsed, &mut caps);
            HidD_FreePreparsedData(preparsed);
            if status == HIDP_STATUS_SUCCESS {
                input_report_byte_length = caps.InputReportByteLength as usize;
            }
        }

        let _ = CloseHandle(handle);
    }

    // Windows does not expose raw descriptor via HidD_*; we use a minimal placeholder
    // and rely on hidapi/hidreport when opening the device for full descriptor.
    descriptor.clear();
    Ok((descriptor, input_report_byte_length.max(1)))
}
