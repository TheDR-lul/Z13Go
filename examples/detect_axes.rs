//! Detect which axes/buttons are ACTUALLY used on each controller.
//! Monitors all XInput slots for 20 seconds, reports min/max of each axis.
//! Usage: cargo run --example detect_axes
//!
//! IMPORTANT: Move the stick and press buttons on each controller during the test!

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

fn main() {
    println!("=== Axis/Button Detection ===");
    println!("Move sticks, press triggers and buttons on ALL controllers!");
    println!("Monitoring for 20 seconds...\n");

    #[derive(Default)]
    struct SlotStats {
        connected: bool,
        lx_min: i16, lx_max: i16,
        ly_min: i16, ly_max: i16,
        rx_min: i16, rx_max: i16,
        ry_min: i16, ry_max: i16,
        lt_max: u8,
        rt_max: u8,
        buttons_seen: u16,
        samples: u64,
    }

    let mut stats = [
        SlotStats::default(),
        SlotStats::default(),
        SlotStats::default(),
        SlotStats::default(),
    ];

    let start = Instant::now();

    // Also try to keep-alive by sending vibration
    for i in 0..4u32 {
        let vib = XINPUT_VIBRATION {
            wLeftMotorSpeed: 0,
            wRightMotorSpeed: 0,
        };
        unsafe { XInputSetState(i, &vib); }
    }

    while start.elapsed() < Duration::from_secs(20) {
        for i in 0..4u32 {
            let idx = i as usize;
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(i, &mut state) };

            if result == 0 {
                stats[idx].connected = true;
                let gp = &state.Gamepad;
                let s = &mut stats[idx];
                s.lx_min = s.lx_min.min(gp.sThumbLX);
                s.lx_max = s.lx_max.max(gp.sThumbLX);
                s.ly_min = s.ly_min.min(gp.sThumbLY);
                s.ly_max = s.ly_max.max(gp.sThumbLY);
                s.rx_min = s.rx_min.min(gp.sThumbRX);
                s.rx_max = s.rx_max.max(gp.sThumbRX);
                s.ry_min = s.ry_min.min(gp.sThumbRY);
                s.ry_max = s.ry_max.max(gp.sThumbRY);
                s.lt_max = s.lt_max.max(gp.bLeftTrigger);
                s.rt_max = s.rt_max.max(gp.bRightTrigger);
                s.buttons_seen |= gp.wButtons.0;
                s.samples += 1;
            }

            // Keep-alive: send zero vibration every 5 seconds
            if start.elapsed().as_millis() % 5000 < 10 {
                let vib = XINPUT_VIBRATION {
                    wLeftMotorSpeed: 0,
                    wRightMotorSpeed: 0,
                };
                unsafe { XInputSetState(i, &vib); }
            }
        }

        // Print live status every 2 seconds
        if start.elapsed().as_millis() % 2000 < 10 {
            println!("[{:.0}s]", start.elapsed().as_secs_f64());
            for i in 0..4 {
                let s = &stats[i];
                if !s.connected { continue; }
                let lx_range = s.lx_max - s.lx_min;
                let ly_range = s.ly_max - s.ly_min;
                let rx_range = s.rx_max - s.rx_min;
                let ry_range = s.ry_max - s.ry_min;
                println!(
                    "  Slot {}: LX[{:>6}..{:>6}]r={:>5} LY[{:>6}..{:>6}]r={:>5} RX[{:>6}..{:>6}]r={:>5} RY[{:>6}..{:>6}]r={:>5} LT:{:>3} RT:{:>3} Btn:0x{:04X}",
                    i,
                    s.lx_min, s.lx_max, lx_range,
                    s.ly_min, s.ly_max, ly_range,
                    s.rx_min, s.rx_max, rx_range,
                    s.ry_min, s.ry_max, ry_range,
                    s.lt_max, s.rt_max, s.buttons_seen,
                );
            }
            println!();
        }

        std::thread::sleep(Duration::from_millis(4));
    }

    println!("\n=== FINAL RESULTS ===\n");

    let deadzone = 3000i32; // Range > 3000 means axis is used

    for i in 0..4 {
        let s = &stats[i];
        if !s.connected {
            println!("Slot {}: not connected\n", i);
            continue;
        }

        println!("Slot {} ({} samples):", i, s.samples);

        let lx_range = (s.lx_max as i32 - s.lx_min as i32).abs();
        let ly_range = (s.ly_max as i32 - s.ly_min as i32).abs();
        let rx_range = (s.rx_max as i32 - s.rx_min as i32).abs();
        let ry_range = (s.ry_max as i32 - s.ry_min as i32).abs();

        let has_lstick = lx_range > deadzone || ly_range > deadzone;
        let has_rstick = rx_range > deadzone || ry_range > deadzone;
        let has_lt = s.lt_max > 10;
        let has_rt = s.rt_max > 10;

        println!("  Left Stick:  {} (range X:{}, Y:{})", 
            if has_lstick { "ACTIVE" } else { "inactive" }, lx_range, ly_range);
        println!("  Right Stick: {} (range X:{}, Y:{})",
            if has_rstick { "ACTIVE" } else { "inactive" }, rx_range, ry_range);
        println!("  Left Trigger:  {} (max: {})", if has_lt { "ACTIVE" } else { "inactive" }, s.lt_max);
        println!("  Right Trigger: {} (max: {})", if has_rt { "ACTIVE" } else { "inactive" }, s.rt_max);

        // Decode buttons seen
        let mut btn_names = Vec::new();
        if s.buttons_seen & 0x1000 != 0 { btn_names.push("A"); }
        if s.buttons_seen & 0x2000 != 0 { btn_names.push("B"); }
        if s.buttons_seen & 0x4000 != 0 { btn_names.push("X"); }
        if s.buttons_seen & 0x8000 != 0 { btn_names.push("Y"); }
        if s.buttons_seen & 0x0001 != 0 { btn_names.push("DUp"); }
        if s.buttons_seen & 0x0002 != 0 { btn_names.push("DDown"); }
        if s.buttons_seen & 0x0004 != 0 { btn_names.push("DLeft"); }
        if s.buttons_seen & 0x0008 != 0 { btn_names.push("DRight"); }
        if s.buttons_seen & 0x0010 != 0 { btn_names.push("Start"); }
        if s.buttons_seen & 0x0020 != 0 { btn_names.push("Back"); }
        if s.buttons_seen & 0x0040 != 0 { btn_names.push("LThumb"); }
        if s.buttons_seen & 0x0080 != 0 { btn_names.push("RThumb"); }
        if s.buttons_seen & 0x0100 != 0 { btn_names.push("LB"); }
        if s.buttons_seen & 0x0200 != 0 { btn_names.push("RB"); }

        println!("  Buttons seen: {} (raw: 0x{:04X})", 
            if btn_names.is_empty() { "(none)".to_string() } else { btn_names.join(", ") },
            s.buttons_seen
        );

        // Guess controller side
        if has_lstick && !has_rstick {
            println!("  >>> Likely: LEFT controller (left stick active)");
        } else if has_rstick && !has_lstick {
            println!("  >>> Likely: RIGHT controller (right stick active)");
        } else if has_lstick && has_rstick {
            println!("  >>> Both sticks active - full gamepad or both mapped");
        } else {
            println!("  >>> No stick activity detected - move the stick!");
        }
        println!();
    }
}
