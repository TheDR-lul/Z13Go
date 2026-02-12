//! Scan ALL HID devices (not just Legion/Xbox filtered).
//! Shows everything hidapi can see. Useful for detecting D-input mode controllers.
//!
//! Usage: cargo run --example scan_all_hid

fn main() {
    println!("=== Full HID Device Scan ===\n");
    
    let api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            println!("Failed to init hidapi: {}", e);
            return;
        }
    };

    let devices: Vec<_> = api.device_list().collect();
    println!("Total HID devices: {}\n", devices.len());

    // Show ALL gamepads / joysticks / game controllers
    // Usage Page 0x01 = Generic Desktop, Usage 0x04 = Joystick, 0x05 = Gamepad
    println!("--- Gamepads & Joysticks (Usage Page 0x01, Usage 0x04/0x05) ---");
    let mut gamepad_count = 0;
    for dev in &devices {
        if dev.usage_page() == 0x01 && (dev.usage() == 0x04 || dev.usage() == 0x05) {
            gamepad_count += 1;
            print_device(dev, gamepad_count);
        }
    }
    if gamepad_count == 0 {
        println!("  (none found)");
    }

    // Show all devices with known controller VIDs
    println!("\n--- Devices with VID 045E (Microsoft/Xbox) ---");
    let mut ms_count = 0;
    for dev in &devices {
        if dev.vendor_id() == 0x045E {
            ms_count += 1;
            print_device(dev, ms_count);
        }
    }
    if ms_count == 0 {
        println!("  (none found)");
    }

    println!("\n--- Devices with VID 17EF (Lenovo) ---");
    let mut lenovo_count = 0;
    for dev in &devices {
        if dev.vendor_id() == 0x17EF {
            lenovo_count += 1;
            print_device(dev, lenovo_count);
        }
    }
    if lenovo_count == 0 {
        println!("  (none found)");
    }

    // Also show XInput state
    println!("\n--- XInput Status ---");
    use windows::Win32::UI::Input::XboxController::*;
    for i in 0..4u32 {
        let mut state = XINPUT_STATE::default();
        let result = unsafe { XInputGetState(i, &mut state) };
        if result == 0 {
            println!("  Slot {}: CONNECTED (packet {})", i, state.dwPacketNumber);
        } else {
            println!("  Slot {}: disconnected", i);
        }
    }

    println!("\n=== Scan complete ===");
}

fn print_device(dev: &hidapi::DeviceInfo, num: usize) {
    let product = dev.product_string().unwrap_or_default();
    let manufacturer = dev.manufacturer_string().unwrap_or_default();
    let serial = dev.serial_number().unwrap_or_default();
    let path = dev.path().to_string_lossy();
    
    println!("  #{} VID:{:04X} PID:{:04X} UsagePage:0x{:04X} Usage:0x{:04X}",
        num, dev.vendor_id(), dev.product_id(), dev.usage_page(), dev.usage());
    println!("     Product: {} | Mfg: {} | Serial: {}", product, manufacturer, serial);
    println!("     Bus: {:?} | IF: {} | Path: {}",
        dev.bus_type(), dev.interface_number(), 
        if path.len() > 80 { &path[..80] } else { &path });
    println!();
}
