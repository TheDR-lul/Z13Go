//! Try HidD_GetInputReport to bypass XInput queue consumption.
//!
//! Usage: cargo run --release --example hid_get_report

use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;

const HIDP_STATUS_SUCCESS: NTSTATUS = NTSTATUS(0x00110000u32 as i32);

fn main() {
    println!("=== HidD_GetInputReport Direct Test ===\n");

    let api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            println!("Failed to init hidapi: {}", e);
            return;
        }
    };

    let gamepads: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == 0x045E && d.product_id() == 0x02E0)
        .collect();

    if gamepads.is_empty() {
        println!("No controllers found (VID:045E PID:02E0).");
        return;
    }

    for dev in &gamepads {
        let serial = dev.serial_number().unwrap_or("?");
        let path_str = dev.path().to_string_lossy();
        println!("Controller: serial={}", serial);
        println!("  Path: {}", &path_str[..path_str.len().min(100)]);

        let path_wide: Vec<u16> = path_str.encode_utf16().chain(std::iter::once(0)).collect();

        let access_modes: &[(u32, &str)] = &[
            (0, "query-only"),
            (GENERIC_READ.0, "READ"),
            (GENERIC_WRITE.0, "WRITE"),
            (GENERIC_READ.0 | GENERIC_WRITE.0, "READ|WRITE"),
        ];

        for &(access, desc) in access_modes {
            unsafe {
                let handle = CreateFileW(
                    windows::core::PCWSTR(path_wide.as_ptr()),
                    access,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                );

                match handle {
                    Ok(h) => {
                        print!("  [{}] CreateFile: OK", desc);

                        let mut preparsed = PHIDP_PREPARSED_DATA(0);
                        if HidD_GetPreparsedData(h, &mut preparsed).as_bool() {
                            print!(" | Preparsed: OK");

                            let mut caps = HIDP_CAPS::default();
                            let caps_status = HidP_GetCaps(preparsed, &mut caps);
                            if caps_status == HIDP_STATUS_SUCCESS {
                                println!();
                                println!("    UsagePage:0x{:04X} Usage:0x{:04X}", caps.UsagePage, caps.Usage);
                                println!("    InputLen:{} OutputLen:{} FeatureLen:{}",
                                    caps.InputReportByteLength, caps.OutputReportByteLength, caps.FeatureReportByteLength);
                                println!("    Buttons:{} Values:{} DataIdx:{}",
                                    caps.NumberInputButtonCaps, caps.NumberInputValueCaps, caps.NumberInputDataIndices);

                                // Value caps (axes)
                                if caps.NumberInputValueCaps > 0 {
                                    let mut vc = vec![HIDP_VALUE_CAPS::default(); caps.NumberInputValueCaps as usize];
                                    let mut n = caps.NumberInputValueCaps;
                                    if HidP_GetValueCaps(HidP_Input, vc.as_mut_ptr(), &mut n, preparsed) == HIDP_STATUS_SUCCESS {
                                        for (i, v) in vc[..n as usize].iter().enumerate() {
                                            println!("    ValCap[{}] Page:0x{:04X} Usage:0x{:04X}-0x{:04X} Min:{} Max:{} Bits:{}",
                                                i, v.UsagePage, v.Anonymous.Range.UsageMin, v.Anonymous.Range.UsageMax,
                                                v.LogicalMin, v.LogicalMax, v.BitSize);
                                        }
                                    }
                                }

                                // Button caps
                                if caps.NumberInputButtonCaps > 0 {
                                    let mut bc = vec![HIDP_BUTTON_CAPS::default(); caps.NumberInputButtonCaps as usize];
                                    let mut n = caps.NumberInputButtonCaps;
                                    if HidP_GetButtonCaps(HidP_Input, bc.as_mut_ptr(), &mut n, preparsed) == HIDP_STATUS_SUCCESS {
                                        for (i, b) in bc[..n as usize].iter().enumerate() {
                                            println!("    BtnCap[{}] Page:0x{:04X} Usage:0x{:04X}-0x{:04X} Range:{}",
                                                i, b.UsagePage, b.Anonymous.Range.UsageMin, b.Anonymous.Range.UsageMax,
                                                b.IsRange.as_bool());
                                        }
                                    }
                                }

                                // Try HidD_GetInputReport
                                let rlen = caps.InputReportByteLength as usize;
                                if rlen > 0 {
                                    println!("    GetInputReport (len={}):", rlen);
                                    for attempt in 0..5 {
                                        let mut buf = vec![0u8; rlen];
                                        // Try report ID 0 first, then 1
                                        let rid = if attempt < 3 { 0 } else { 1 };
                                        buf[0] = rid;
                                        let ok = HidD_GetInputReport(h, buf.as_mut_ptr() as *mut _, rlen as u32);
                                        if ok.as_bool() {
                                            print!("      [rid={}] ", rid);
                                            for b in &buf[..rlen.min(48)] {
                                                print!("{:02X} ", b);
                                            }
                                            if rlen > 48 { print!("..."); }
                                            println!(" ({} bytes)", rlen);
                                        } else {
                                            let err = GetLastError();
                                            println!("      [rid={}] FAILED (err={})", rid, err.0);
                                        }
                                        std::thread::sleep(std::time::Duration::from_millis(30));
                                    }
                                }

                                // Try feature reports
                                let flen = caps.FeatureReportByteLength as usize;
                                if flen > 0 {
                                    println!("    GetFeature (len={}):", flen);
                                    for rid in 0..3u8 {
                                        let mut buf = vec![0u8; flen];
                                        buf[0] = rid;
                                        let ok = HidD_GetFeature(h, buf.as_mut_ptr() as *mut _, flen as u32);
                                        if ok.as_bool() {
                                            print!("      [rid={}] ", rid);
                                            for b in &buf[..flen.min(48)] {
                                                print!("{:02X} ", b);
                                            }
                                            println!();
                                        } else {
                                            let err = GetLastError();
                                            println!("      [rid={}] FAILED (err={})", rid, err.0);
                                        }
                                    }
                                }
                            } else {
                                println!(" | GetCaps: FAILED (status=0x{:08X})", caps_status.0 as u32);
                            }
                            HidD_FreePreparsedData(preparsed);
                        } else {
                            let err = GetLastError();
                            println!(" | Preparsed: FAILED (err={})", err.0);
                        }
                        let _ = CloseHandle(h);
                    }
                    Err(e) => {
                        println!("  [{}] CreateFile: FAILED - {}", desc, e);
                    }
                }
            }
        }
        println!();
    }
    println!("=== Done ===");
}
