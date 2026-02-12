//! Windows.Gaming.Input (WGI) RawGameController monitor with proper WinRT init.
//!
//! Usage: cargo run --release --example wgi_monitor

use std::time::{Duration, Instant};
use windows::Gaming::Input::{Gamepad, RawGameController, GameControllerSwitchPosition};

fn main() {
    println!("=== Windows.Gaming.Input Monitor ===\n");

    // Initialize WinRT (MTA)
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }

    // Wait a bit for controller detection
    println!("Waiting for controllers (5 seconds)...");

    let start = Instant::now();
    let mut found = 0u32;

    while start.elapsed() < Duration::from_secs(5) {
        if let Ok(controllers) = RawGameController::RawGameControllers() {
            let n = controllers.Size().unwrap_or(0);
            if n != found {
                found = n;
                println!("  Found {} RawGameController(s)", n);
            }
        }
        if let Ok(gamepads) = Gamepad::Gamepads() {
            let n = gamepads.Size().unwrap_or(0);
            if n > 0 {
                println!("  Found {} Gamepad(s)", n);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    // Show Gamepads
    if let Ok(gamepads) = Gamepad::Gamepads() {
        let count = gamepads.Size().unwrap_or(0);
        println!("\n--- Gamepads: {} ---", count);
        for i in 0..count {
            if let Ok(gp) = gamepads.GetAt(i) {
                println!("  Gamepad #{}", i);
                // Read initial state
                if let Ok(reading) = gp.GetCurrentReading() {
                    println!("    LStick: ({:.3}, {:.3})", reading.LeftThumbstickX, reading.LeftThumbstickY);
                    println!("    RStick: ({:.3}, {:.3})", reading.RightThumbstickX, reading.RightThumbstickY);
                    println!("    LT: {:.3}  RT: {:.3}", reading.LeftTrigger, reading.RightTrigger);
                    println!("    Buttons: 0x{:08X}", reading.Buttons.0);
                }
            }
        }
    }

    // Show RawGameControllers
    let controllers = match RawGameController::RawGameControllers() {
        Ok(c) => c,
        Err(e) => {
            println!("Failed: {}", e);
            return;
        }
    };

    let count = controllers.Size().unwrap_or(0);
    println!("\n--- RawGameControllers: {} ---", count);

    if count == 0 {
        println!("No controllers detected by WGI.");
        println!("This often happens in console apps.");
        println!("Trying to register for controller events...");

        // Try listening for controller added events
        let token = RawGameController::RawGameControllerAdded(&windows::Foundation::EventHandler::new(
            |_, ctrl: &Option<RawGameController>| {
                if let Some(c) = ctrl {
                    let axes = c.AxisCount().unwrap_or(0);
                    let buttons = c.ButtonCount().unwrap_or(0);
                    println!("  EVENT: Controller added! {} axes, {} buttons", axes, buttons);
                }
                Ok(())
            }
        ));

        if let Ok(t) = token {
            println!("Event handler registered. Waiting 10 more seconds...");
            println!("Try reconnecting a controller now.");
            std::thread::sleep(Duration::from_secs(10));

            // Check again
            if let Ok(c) = RawGameController::RawGameControllers() {
                let n = c.Size().unwrap_or(0);
                println!("After wait: {} controllers", n);
            }

            let _ = RawGameController::RemoveRawGameControllerAdded(t);
        }

        return;
    }

    for i in 0..count {
        let ctrl = controllers.GetAt(i).unwrap();
        let axes = ctrl.AxisCount().unwrap_or(0);
        let buttons = ctrl.ButtonCount().unwrap_or(0);
        let switches = ctrl.SwitchCount().unwrap_or(0);

        println!(
            "\nController #{}: {} axes, {} buttons, {} switches",
            i, axes, buttons, switches,
        );

        let vid = ctrl.HardwareVendorId().unwrap_or(0);
        let pid = ctrl.HardwareProductId().unwrap_or(0);
        println!("  VID:{:04X} PID:{:04X}", vid, pid);

        if let Ok(name) = ctrl.DisplayName() {
            println!("  Name: {}", name);
        }
    }

    // Monitor all controllers
    println!("\n--- Monitoring (Ctrl+C to stop) ---\n");

    struct CtrlState {
        ctrl: RawGameController,
        axes: Vec<f64>,
        btns: Vec<bool>,
        sws: Vec<GameControllerSwitchPosition>,
        prev_axes: Vec<f64>,
        prev_btns: Vec<bool>,
    }

    let mut states: Vec<CtrlState> = (0..count)
        .map(|i| {
            let c = controllers.GetAt(i).unwrap();
            let na = c.AxisCount().unwrap_or(0) as usize;
            let nb = c.ButtonCount().unwrap_or(0) as usize;
            let ns = c.SwitchCount().unwrap_or(0) as usize;
            CtrlState {
                ctrl: c,
                axes: vec![0.0; na],
                btns: vec![false; nb],
                sws: vec![GameControllerSwitchPosition::Center; ns],
                prev_axes: vec![0.0; na],
                prev_btns: vec![false; nb],
            }
        })
        .collect();

    let start = Instant::now();
    let mut last = Instant::now();

    loop {
        for (idx, s) in states.iter_mut().enumerate() {
            let _ = s.ctrl.GetCurrentReading(&mut s.btns, &mut s.sws, &mut s.axes);

            let changed = s.axes.iter().zip(&s.prev_axes).any(|(a, b)| (a - b).abs() > 0.001)
                || s.btns != s.prev_btns;

            if changed {
                print!("[{:6.1}s] C#{} Axes:", start.elapsed().as_secs_f32(), idx);
                for (i, &a) in s.axes.iter().enumerate() {
                    let c = (a - s.prev_axes.get(i).copied().unwrap_or(0.0)).abs() > 0.001;
                    if c { print!(" \x1b[93m{}={:.3}\x1b[0m", i, a); }
                    else { print!(" {}={:.3}", i, a); }
                }
                let pressed: Vec<usize> = s.btns.iter().enumerate().filter(|(_, &b)| b).map(|(i, _)| i).collect();
                print!("  Btn:{:?}", pressed);
                for (i, &sw) in s.sws.iter().enumerate() {
                    let d = match sw {
                        GameControllerSwitchPosition::Up => "U",
                        GameControllerSwitchPosition::UpRight => "UR",
                        GameControllerSwitchPosition::Right => "R",
                        GameControllerSwitchPosition::DownRight => "DR",
                        GameControllerSwitchPosition::Down => "D",
                        GameControllerSwitchPosition::DownLeft => "DL",
                        GameControllerSwitchPosition::Left => "L",
                        GameControllerSwitchPosition::UpLeft => "UL",
                        _ => "C",
                    };
                    print!("  Sw{}:{}", i, d);
                }
                println!();

                s.prev_axes = s.axes.clone();
                s.prev_btns = s.btns.clone();
                last = Instant::now();
            }
        }

        std::thread::sleep(Duration::from_millis(2));
        if last.elapsed() > Duration::from_secs(15) {
            println!("[{:6.1}s] Waiting...", start.elapsed().as_secs_f32());
            last = Instant::now();
        }
    }
}
