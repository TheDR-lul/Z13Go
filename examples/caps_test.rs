//! Check XInputGetCapabilities and XInputGetBatteryInformation for all slots.
//! Helps understand if we can distinguish left/right controllers.

use std::time::Duration;
use windows::Win32::UI::Input::XboxController::*;

fn main() {
    println!("=== XInput Capabilities & Battery Test ===\n");

    // Keep-alive for all
    for i in 0..4u32 {
        let vib = XINPUT_VIBRATION { wLeftMotorSpeed: 1, wRightMotorSpeed: 0 };
        unsafe { XInputSetState(i, &vib); }
        std::thread::sleep(Duration::from_millis(2));
        let vib_off = XINPUT_VIBRATION { wLeftMotorSpeed: 0, wRightMotorSpeed: 0 };
        unsafe { XInputSetState(i, &vib_off); }
    }

    for i in 0..4u32 {
        let mut state = XINPUT_STATE::default();
        let result = unsafe { XInputGetState(i, &mut state) };
        if result != 0 {
            println!("Slot {}: NOT CONNECTED\n", i);
            continue;
        }

        println!("Slot {}: CONNECTED", i);
        println!("  State packet: {}", state.dwPacketNumber);
        println!("  Buttons raw:  0x{:04X}", state.Gamepad.wButtons.0);
        println!("  LX={} LY={} RX={} RY={}", 
            state.Gamepad.sThumbLX, state.Gamepad.sThumbLY,
            state.Gamepad.sThumbRX, state.Gamepad.sThumbRY);
        println!("  LT={} RT={}", state.Gamepad.bLeftTrigger, state.Gamepad.bRightTrigger);

        // Capabilities
        let mut caps = XINPUT_CAPABILITIES::default();
        let result = unsafe { XInputGetCapabilities(i, XINPUT_FLAG(1), &mut caps) };
        if result == 0 {
            println!("  Capabilities:");
            println!("    Type:     {:?} (raw={})", caps.Type, caps.Type.0);
            println!("    SubType:  {:?} (raw={})", caps.SubType, caps.SubType.0);
            println!("    Flags:    0x{:04X}", caps.Flags.0);
            println!("    Gamepad buttons mask: 0x{:04X}", caps.Gamepad.wButtons.0);
            println!("    Gamepad LT: {}  RT: {}", caps.Gamepad.bLeftTrigger, caps.Gamepad.bRightTrigger);
            println!("    Gamepad LX: {}  LY: {}  RX: {}  RY: {}", 
                caps.Gamepad.sThumbLX, caps.Gamepad.sThumbLY,
                caps.Gamepad.sThumbRX, caps.Gamepad.sThumbRY);
            println!("    Vibration L: {}  R: {}", caps.Vibration.wLeftMotorSpeed, caps.Vibration.wRightMotorSpeed);
        } else {
            println!("  Capabilities: ERROR {}", result);
        }

        // Battery info
        let mut battery = XINPUT_BATTERY_INFORMATION::default();
        let result = unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE(0), &mut battery) };
        if result == 0 {
            println!("  Battery:");
            println!("    Type:  {:?} (raw={})", battery.BatteryType, battery.BatteryType.0);
            println!("    Level: {:?} (raw={})", battery.BatteryLevel, battery.BatteryLevel.0);
        } else {
            println!("  Battery: ERROR {}", result);
        }

        println!();
    }

    // Full button test with decoded names
    println!("--- Full button decode for reference ---");
    let all_bits: [(u16, &str); 16] = [
        (0x0001, "DPad_Up"),
        (0x0002, "DPad_Down"),
        (0x0004, "DPad_Left"),
        (0x0008, "DPad_Right"),
        (0x0010, "Start"),
        (0x0020, "Back"),
        (0x0040, "LThumb"),
        (0x0080, "RThumb"),
        (0x0100, "LB"),
        (0x0200, "RB"),
        (0x0400, "Guide"),
        (0x0800, "Reserved_0x0800"),
        (0x1000, "A"),
        (0x2000, "B"),
        (0x4000, "X"),
        (0x8000, "Y"),
    ];
    println!("XInput button bits:");
    for (bit, name) in &all_bits {
        println!("  0x{:04X} = {}", bit, name);
    }
}
