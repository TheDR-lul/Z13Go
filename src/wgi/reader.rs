//! WGI Gamepad reader — polls Windows.Gaming.Input Gamepad objects.
//!
//! Unlike XInput, WGI gives us full controller data:
//! - Analog triggers (LeftTrigger, RightTrigger as f64 0.0..1.0)
//! - Sticks (f64 -1.0..1.0)
//! - Proper button bitmask
//!
//! This runs in a dedicated polling thread, similar to XInputReader.

use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

// WGI gamepad state snapshot
#[derive(Debug, Clone)]
pub struct WgiGamepadState {
    /// Index in WGI's Gamepad list (may change on reconnect)
    pub index: usize,
    /// Is this gamepad currently available?
    pub connected: bool,

    // Sticks: -1.0 to 1.0
    pub left_stick_x: f64,
    pub left_stick_y: f64,
    pub right_stick_x: f64,
    pub right_stick_y: f64,

    // Triggers: 0.0 to 1.0
    pub left_trigger: f64,
    pub right_trigger: f64,

    // Raw button flags from GamepadButtons
    pub buttons: u32,

    // Decoded button names
    pub pressed_buttons: Vec<&'static str>,

    // VID/PID from RawGameController (if available)
    pub vid: u16,
    pub pid: u16,
    pub display_name: String,

    // Stats
    pub last_update: Option<Instant>,
    pub update_count: u64,

    // RawGameController axes (for debugging — all 6 axes)
    pub raw_axes: Vec<f64>,
    pub raw_button_count: usize,
}

impl Default for WgiGamepadState {
    fn default() -> Self {
        Self {
            index: 0,
            connected: false,
            left_stick_x: 0.0,
            left_stick_y: 0.0,
            right_stick_x: 0.0,
            right_stick_y: 0.0,
            left_trigger: 0.0,
            right_trigger: 0.0,
            buttons: 0,
            pressed_buttons: Vec::new(),
            vid: 0,
            pid: 0,
            display_name: String::new(),
            last_update: None,
            update_count: 0,
            raw_axes: Vec::new(),
            raw_button_count: 0,
        }
    }
}

impl WgiGamepadState {
    /// Any stick/trigger/button activity (non-neutral)?
    pub fn has_activity(&self) -> bool {
        self.left_stick_x.abs() > 0.05
            || self.left_stick_y.abs() > 0.05
            || self.right_stick_x.abs() > 0.05
            || self.right_stick_y.abs() > 0.05
            || self.left_trigger > 0.05
            || self.right_trigger > 0.05
            || self.buttons != 0
    }
}

pub type SharedWgiState = Arc<RwLock<WgiGamepadState>>;

/// Manages WGI gamepad polling thread.
/// Supports up to MAX_GAMEPADS simultaneous gamepads.
pub struct WgiReader {
    states: Vec<SharedWgiState>,
    gamepad_count: Arc<RwLock<usize>>,
    running: Arc<AtomicBool>,
    thread_handle: Option<std::thread::JoinHandle<()>>,
}

const MAX_GAMEPADS: usize = 4;

impl WgiReader {
    /// Create a new WGI reader and start polling.
    pub fn new() -> Self {
        let states: Vec<SharedWgiState> = (0..MAX_GAMEPADS)
            .map(|_| Arc::new(RwLock::new(WgiGamepadState::default())))
            .collect();
        let gamepad_count = Arc::new(RwLock::new(0usize));
        let running = Arc::new(AtomicBool::new(true));

        let states_clone = states.clone();
        let count_clone = gamepad_count.clone();
        let running_clone = running.clone();

        let thread_handle = std::thread::Builder::new()
            .name("wgi-poller".into())
            .spawn(move || {
                poll_loop(states_clone, count_clone, running_clone);
            })
            .expect("Failed to spawn WGI polling thread");

        Self {
            states,
            gamepad_count,
            running,
            thread_handle: Some(thread_handle),
        }
    }

    /// Get shared state for gamepad at index.
    pub fn state(&self, index: usize) -> Option<&SharedWgiState> {
        self.states.get(index)
    }

    /// Get all shared states.
    pub fn all_states(&self) -> &[SharedWgiState] {
        &self.states
    }

    /// How many gamepads are currently connected.
    pub fn connected_count(&self) -> usize {
        *self.gamepad_count.read()
    }

    /// Stop the polling thread.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(h) = self.thread_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for WgiReader {
    fn drop(&mut self) {
        self.stop();
    }
}

// Button decoding from GamepadButtons flags
fn decode_gamepad_buttons(flags: u32) -> Vec<&'static str> {
    use windows::Gaming::Input::GamepadButtons;

    let mut names = Vec::new();
    let b = GamepadButtons(flags);
    if (b & GamepadButtons::A) != GamepadButtons(0) { names.push("A"); }
    if (b & GamepadButtons::B) != GamepadButtons(0) { names.push("B"); }
    if (b & GamepadButtons::X) != GamepadButtons(0) { names.push("X"); }
    if (b & GamepadButtons::Y) != GamepadButtons(0) { names.push("Y"); }
    if (b & GamepadButtons::DPadUp) != GamepadButtons(0) { names.push("DUp"); }
    if (b & GamepadButtons::DPadDown) != GamepadButtons(0) { names.push("DDown"); }
    if (b & GamepadButtons::DPadLeft) != GamepadButtons(0) { names.push("DLeft"); }
    if (b & GamepadButtons::DPadRight) != GamepadButtons(0) { names.push("DRight"); }
    if (b & GamepadButtons::LeftShoulder) != GamepadButtons(0) { names.push("LB"); }
    if (b & GamepadButtons::RightShoulder) != GamepadButtons(0) { names.push("RB"); }
    if (b & GamepadButtons::LeftThumbstick) != GamepadButtons(0) { names.push("LThumb"); }
    if (b & GamepadButtons::RightThumbstick) != GamepadButtons(0) { names.push("RThumb"); }
    if (b & GamepadButtons::Menu) != GamepadButtons(0) { names.push("Menu"); }
    if (b & GamepadButtons::View) != GamepadButtons(0) { names.push("View"); }
    names
}

fn poll_loop(
    states: Vec<SharedWgiState>,
    gamepad_count: Arc<RwLock<usize>>,
    running: Arc<AtomicBool>,
) {
    use windows::Gaming::Input::{Gamepad, RawGameController};

    // Initialize COM for WinRT
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }

    tracing::info!("WGI polling thread started");

    let mut prev_count = 0u32;

    while running.load(Ordering::Relaxed) {
        // Get current gamepad list
        let gamepads = match Gamepad::Gamepads() {
            Ok(g) => g,
            Err(e) => {
                tracing::error!("WGI Gamepad::Gamepads failed: {}", e);
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }
        };

        let count = gamepads.Size().unwrap_or(0);
        if count != prev_count {
            tracing::info!("WGI: {} gamepad(s) detected", count);
            prev_count = count;
        }

        // Update shared count
        {
            let mut c = gamepad_count.write();
            *c = count as usize;
        }

        let now = Instant::now();

        // Read each gamepad
        for i in 0..MAX_GAMEPADS {
            let mut state = states[i].write();

            if (i as u32) < count {
                let gp = match gamepads.GetAt(i as u32) {
                    Ok(g) => g,
                    Err(_) => {
                        state.connected = false;
                        continue;
                    }
                };

                let reading = match gp.GetCurrentReading() {
                    Ok(r) => r,
                    Err(_) => {
                        state.connected = false;
                        continue;
                    }
                };

                state.index = i;
                state.connected = true;
                state.left_stick_x = reading.LeftThumbstickX;
                state.left_stick_y = reading.LeftThumbstickY;
                state.right_stick_x = reading.RightThumbstickX;
                state.right_stick_y = reading.RightThumbstickY;
                state.left_trigger = reading.LeftTrigger;
                state.right_trigger = reading.RightTrigger;
                state.buttons = reading.Buttons.0;
                state.pressed_buttons = decode_gamepad_buttons(reading.Buttons.0);
                state.last_update = Some(now);
                state.update_count += 1;

                // Try to get VID/PID from corresponding RawGameController
                if state.vid == 0 {
                    if let Ok(raw) = RawGameController::FromGameController(&gp) {
                        state.vid = raw.HardwareVendorId().unwrap_or(0);
                        state.pid = raw.HardwareProductId().unwrap_or(0);
                        state.display_name = raw.DisplayName()
                            .map(|s| s.to_string())
                            .unwrap_or_default();
                        state.raw_button_count = raw.ButtonCount().unwrap_or(0) as usize;

                        // Read raw axes for debugging
                        let axis_count = raw.AxisCount().unwrap_or(0) as usize;
                        let btn_count = raw.ButtonCount().unwrap_or(0) as usize;
                        let sw_count = raw.SwitchCount().unwrap_or(0) as usize;
                        let mut axes = vec![0.0f64; axis_count];
                        let mut btns = vec![false; btn_count];
                        let mut sws = vec![
                            windows::Gaming::Input::GameControllerSwitchPosition::Center;
                            sw_count
                        ];
                        let _ = raw.GetCurrentReading(&mut btns, &mut sws, &mut axes);
                        state.raw_axes = axes;
                    }
                }

                // Update raw axes each frame for debugging
                if !state.display_name.is_empty() {
                    if let Ok(raw) = RawGameController::FromGameController(&gp) {
                        let axis_count = raw.AxisCount().unwrap_or(0) as usize;
                        let btn_count = raw.ButtonCount().unwrap_or(0) as usize;
                        let sw_count = raw.SwitchCount().unwrap_or(0) as usize;
                        let mut axes = vec![0.0f64; axis_count];
                        let mut btns = vec![false; btn_count];
                        let mut sws = vec![
                            windows::Gaming::Input::GameControllerSwitchPosition::Center;
                            sw_count
                        ];
                        let _ = raw.GetCurrentReading(&mut btns, &mut sws, &mut axes);
                        state.raw_axes = axes;
                    }
                }
            } else {
                state.connected = false;
            }
        }

        // Sleep ~4ms for ~250Hz polling (same as XInput)
        std::thread::sleep(Duration::from_millis(4));
    }

    tracing::info!("WGI polling thread stopped");
}
