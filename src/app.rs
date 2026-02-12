//! Root egui application: holds shared state and coordinates panels.

use eframe::egui;

use crate::aggregation::remap::{
    self, AggregatedXInput, RemapProfile, RemappedState, StickRotation,
};
use crate::gui::{controller_viz, descriptor_tree, hex_monitor, learning_mode};
use crate::hid_layer::types::DeviceInfo;
use crate::wgi::WgiReader;
use crate::wgi::reader::WgiGamepadState;
use crate::xinput::reader::XInputReader;
use crate::xinput::state::ControllerAssignment;

/// Shared app state accessible from GUI and background threads.
pub struct AppState {
    /// Discovered HID devices (from last scan).
    pub discovered_devices: Vec<DeviceInfo>,
    /// ALL HID devices (full scan, no VID filter).
    pub all_hid_devices: Vec<DeviceInfo>,
    /// Status/error from last scan.
    pub scan_status: String,
    /// ViGEm connected status.
    pub vigem_connected: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            discovered_devices: Vec::new(),
            all_hid_devices: Vec::new(),
            scan_status: String::new(),
            vigem_connected: false,
        }
    }
}

pub struct Z13GoApp {
    pub state: AppState,
    selected_tab: usize,
    dark_mode: bool,

    // XInput
    xinput_reader: XInputReader,

    // WGI (Windows.Gaming.Input) — provides analog triggers and full data
    wgi_reader: WgiReader,

    // Assignment UI state
    assignment_mode: AssignmentMode,

    // Track which slot was assigned during WaitingForLeft, to skip it during WaitingForRight
    left_assigned_slot: Option<usize>,

    // Joy-Con remap profiles (applied per-controller)
    remap_left: RemapProfile,
    remap_right: RemapProfile,
    remap_enabled: bool,

    // Cached remapped states for display
    remapped_left: Option<RemappedState>,
    remapped_right: Option<RemappedState>,
    aggregated: AggregatedXInput,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AssignmentMode {
    None,
    /// Waiting for user to press button on the controller they want as Left.
    WaitingForLeft,
    /// Waiting for user to press button on the controller they want as Right.
    WaitingForRight,
}

impl Z13GoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        // Start XInput polling
        let xinput_reader = XInputReader::new();
        // Start WGI polling (gives us analog triggers)
        let wgi_reader = WgiReader::new();

        let mut app = Self {
            state: AppState::default(),
            selected_tab: 0,
            dark_mode: true,
            xinput_reader,
            wgi_reader,
            assignment_mode: AssignmentMode::None,
            left_assigned_slot: None,
            remap_left: RemapProfile::legion_go2_left(),
            remap_right: RemapProfile::legion_go2_right(),
            remap_enabled: true,
            remapped_left: None,
            remapped_right: None,
            aggregated: AggregatedXInput::default(),
        };
        app.rescan_devices();
        app
    }

    fn rescan_devices(&mut self) {
        // Scan for known Legion devices
        match crate::hid_layer::enumerate_hidapi_devices(true) {
            Ok(devs) => {
                let count = devs.len();
                self.state.discovered_devices = devs;
                self.state.scan_status = format!("Found {} Legion HID device(s)", count);
            }
            Err(e) => {
                self.state.scan_status = format!("Scan error: {}", e);
            }
        }
        if self.state.discovered_devices.is_empty() {
            match crate::hid_layer::enumerate_hid_devices(true) {
                Ok(devs) => {
                    let count = devs.len();
                    self.state.discovered_devices = devs;
                    self.state.scan_status = format!("Found {} Legion HID device(s) (SetupDi)", count);
                }
                Err(e) => {
                    self.state.scan_status = format!("SetupDi scan error: {}", e);
                }
            }
        }

        // Full scan: ALL HID devices (no filter) to find Joy-Con interfaces
        match crate::hid_layer::enumerate_hidapi_devices(false) {
            Ok(devs) => {
                self.state.all_hid_devices = devs;
            }
            Err(e) => {
                tracing::warn!("Full HID scan failed: {}", e);
            }
        }
    }

    /// Check if any controller has input during assignment mode.
    fn check_assignment(&mut self) {
        // Auto-assign: if exactly 2 controllers are connected and none are assigned,
        // auto-assign slot 0 = Left, slot 1 = Right (most common Legion Go 2 config)
        if self.assignment_mode == AssignmentMode::None {
            let connected: Vec<usize> = (0..4)
                .filter(|&i| self.xinput_reader.state(i).read().connected)
                .collect();
            let any_assigned = (0..4).any(|i| {
                self.xinput_reader.state(i).read().assignment != ControllerAssignment::Unassigned
            });
            if connected.len() >= 2 && !any_assigned {
                // Auto-assign first two connected slots
                self.xinput_reader.state(connected[0]).write().assignment = ControllerAssignment::Left;
                self.xinput_reader.state(connected[0]).write().prev_assignment = ControllerAssignment::Left;
                self.xinput_reader.state(connected[1]).write().assignment = ControllerAssignment::Right;
                self.xinput_reader.state(connected[1]).write().prev_assignment = ControllerAssignment::Right;
                tracing::info!(
                    "Auto-assigned: slot {} = Left, slot {} = Right",
                    connected[0], connected[1]
                );
            }
            return;
        }

        let target = match self.assignment_mode {
            AssignmentMode::WaitingForLeft => ControllerAssignment::Left,
            AssignmentMode::WaitingForRight => ControllerAssignment::Right,
            AssignmentMode::None => return,
        };

        // Find which slot has button activity (not stick, to avoid accidental assignment)
        for i in 0..4 {
            // Skip the slot already assigned as Left when waiting for Right
            if self.assignment_mode == AssignmentMode::WaitingForRight {
                if Some(i) == self.left_assigned_slot {
                    continue;
                }
            }

            let state = self.xinput_reader.state(i);
            let st = state.read();
            if st.connected && st.buttons != 0 {
                drop(st);
                // Assign this slot
                let mut st = state.write();
                st.assignment = target;
                st.prev_assignment = target;
                drop(st);

                // Move to next or done
                match self.assignment_mode {
                    AssignmentMode::WaitingForLeft => {
                        self.left_assigned_slot = Some(i);
                        self.assignment_mode = AssignmentMode::WaitingForRight;
                    }
                    AssignmentMode::WaitingForRight => {
                        self.left_assigned_slot = None;
                        self.assignment_mode = AssignmentMode::None;
                    }
                    _ => {}
                }
                return;
            }
        }
    }
}

impl eframe::App for Z13GoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        // Check assignment mode
        self.check_assignment();

        // Compute remapped states for assigned controllers
        self.update_remap();

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Rescan HID devices").clicked() {
                        self.rescan_devices();
                        ui.close_menu();
                    }
                    if ui.button("Export HID log...").clicked() {
                        ui.close_menu();
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.checkbox(&mut self.dark_mode, "Dark mode").changed() {
                        let visuals = if self.dark_mode {
                            egui::Visuals::dark()
                        } else {
                            egui::Visuals::light()
                        };
                        ctx.set_visuals(visuals);
                    }
                    ui.close_menu();
                });
                ui.separator();
                ui.selectable_value(&mut self.selected_tab, 0, "Controllers");
                ui.selectable_value(&mut self.selected_tab, 1, "HID Descriptor");
                ui.selectable_value(&mut self.selected_tab, 2, "Hex Monitor");
                ui.selectable_value(&mut self.selected_tab, 3, "Debug");
                ui.selectable_value(&mut self.selected_tab, 4, "Learning");
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            match self.selected_tab {
                0 => self.draw_controllers_tab(ui),
                1 => descriptor_tree::panel(ui, &self.state),
                2 => hex_monitor::panel(ui, &self.state),
                3 => self.draw_debug_tab(ui),
                4 => learning_mode::panel(ui, &self.state),
                _ => {}
            }
        });
    }
}

impl Z13GoApp {
    /// Recompute remapped + aggregated states.
    ///
    /// ALWAYS uses XInput slot assignments (Left/Right) as the source of truth.
    /// WGI data is NOT used for assignment — WGI gamepad order doesn't match
    /// XInput slot order, which caused sticks to be swapped.
    /// WGI trigger overlay: if WGI trigger data is non-zero, it can be merged
    /// in the future. For now, xinputhid blocks analog triggers anyway.
    fn update_remap(&mut self) {
        self.remapped_left = None;
        self.remapped_right = None;

        if !self.remap_enabled {
            return;
        }

        // Use XInput assignments — these are set by user or auto-assigned
        for i in 0..4 {
            let st = self.xinput_reader.state(i).read();
            if !st.connected { continue; }
            match st.assignment {
                ControllerAssignment::Left => {
                    self.remapped_left = Some(remap::apply_remap(&st, &self.remap_left));
                }
                ControllerAssignment::Right => {
                    self.remapped_right = Some(remap::apply_remap(&st, &self.remap_right));
                }
                ControllerAssignment::Unassigned => {}
            }
        }

        self.aggregated = remap::aggregate_remapped(
            self.remapped_left.as_ref(),
            self.remapped_right.as_ref(),
        );
    }

    fn draw_controllers_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.heading("Controllers");

        // Count connected controllers
        let connected_count = (0..4)
            .filter(|&i| self.xinput_reader.state(i).read().connected)
            .count();

        // Assignment mode banner
        match self.assignment_mode {
            AssignmentMode::WaitingForLeft => {
                ui.add_space(4.0);
                let banner = egui::Frame::new()
                    .fill(egui::Color32::from_rgb(30, 80, 30))
                    .corner_radius(4.0)
                    .inner_margin(8.0);
                banner.show(ui, |ui| {
                    ui.colored_label(egui::Color32::LIGHT_GREEN,
                        ">> Press any BUTTON on the LEFT controller <<");
                    ui.label(egui::RichText::new("(the one with D-pad and left stick)").weak().small());
                });
            }
            AssignmentMode::WaitingForRight => {
                ui.add_space(4.0);
                let banner = egui::Frame::new()
                    .fill(egui::Color32::from_rgb(30, 30, 80))
                    .corner_radius(4.0)
                    .inner_margin(8.0);
                banner.show(ui, |ui| {
                    ui.colored_label(egui::Color32::LIGHT_BLUE,
                        ">> Press any BUTTON on the RIGHT controller <<");
                    ui.label(egui::RichText::new("(the one with ABXY and right stick)").weak().small());
                });
            }
            AssignmentMode::None => {}
        }

        ui.add_space(4.0);

        // Assignment buttons
        ui.horizontal(|ui| {
            if ui.button("Assign Left then Right").clicked() {
                for i in 0..4 {
                    let mut st = self.xinput_reader.state(i).write();
                    st.assignment = ControllerAssignment::Unassigned;
                }
                self.left_assigned_slot = None;
                self.assignment_mode = AssignmentMode::WaitingForLeft;
            }
            if connected_count >= 2 {
                if ui.button("Quick: Slot 0=Left, 1=Right").clicked() {
                    let connected: Vec<usize> = (0..4)
                        .filter(|&i| self.xinput_reader.state(i).read().connected)
                        .collect();
                    if connected.len() >= 2 {
                        self.xinput_reader.state(connected[0]).write().assignment = ControllerAssignment::Left;
                        self.xinput_reader.state(connected[1]).write().assignment = ControllerAssignment::Right;
                    }
                    self.assignment_mode = AssignmentMode::None;
                }
                if ui.button("Quick: Slot 0=Right, 1=Left").clicked() {
                    let connected: Vec<usize> = (0..4)
                        .filter(|&i| self.xinput_reader.state(i).read().connected)
                        .collect();
                    if connected.len() >= 2 {
                        self.xinput_reader.state(connected[0]).write().assignment = ControllerAssignment::Right;
                        self.xinput_reader.state(connected[1]).write().assignment = ControllerAssignment::Left;
                    }
                    self.assignment_mode = AssignmentMode::None;
                }
            }

            // Show swap only if already assigned
            let has_assignment = (0..4).any(|i| {
                self.xinput_reader.state(i).read().assignment != ControllerAssignment::Unassigned
            });
            if has_assignment {
                if ui.button("Swap L/R").clicked() {
                    for i in 0..4 {
                        let mut st = self.xinput_reader.state(i).write();
                        st.assignment = match st.assignment {
                            ControllerAssignment::Left => ControllerAssignment::Right,
                            ControllerAssignment::Right => ControllerAssignment::Left,
                            ControllerAssignment::Unassigned => ControllerAssignment::Unassigned,
                        };
                    }
                }
                if ui.button("Reset").clicked() {
                    for i in 0..4 {
                        let mut st = self.xinput_reader.state(i).write();
                        st.detected.reset();
                        st.assignment = ControllerAssignment::Unassigned;
                    }
                    self.assignment_mode = AssignmentMode::None;
                }
            }
        });

        ui.label(
            egui::RichText::new(
                "Both controllers present identical XInput layout. Manual assignment required."
            ).weak().small()
        );

        ui.add_space(8.0);
        ui.separator();

        // XInput slots
        for i in 0..4 {
            let st = self.xinput_reader.state(i).read();
            if !st.connected && st.update_count == 0 {
                continue; // Never seen, skip
            }

            let assignment_str = match st.assignment {
                ControllerAssignment::Left => " [LEFT]",
                ControllerAssignment::Right => " [RIGHT]",
                ControllerAssignment::Unassigned => " [unassigned]",
            };
            let assignment_color = match st.assignment {
                ControllerAssignment::Left => egui::Color32::LIGHT_GREEN,
                ControllerAssignment::Right => egui::Color32::LIGHT_BLUE,
                ControllerAssignment::Unassigned => egui::Color32::GRAY,
            };

            let status = if st.connected { "CONNECTED" } else { "DISCONNECTED" };
            let status_color = if st.connected {
                egui::Color32::LIGHT_GREEN
            } else {
                egui::Color32::from_rgb(255, 100, 100)
            };

            let frame_stroke = if st.connected {
                match st.assignment {
                    ControllerAssignment::Left => egui::Stroke::new(1.5, egui::Color32::from_rgb(50, 150, 50)),
                    ControllerAssignment::Right => egui::Stroke::new(1.5, egui::Color32::from_rgb(50, 50, 150)),
                    ControllerAssignment::Unassigned => egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
                }
            } else {
                egui::Stroke::new(1.0, egui::Color32::from_gray(40))
            };

            egui::Frame::new()
                .stroke(frame_stroke)
                .corner_radius(4.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Slot {}", i))
                            .strong()
                            .size(16.0),
                    );
                    ui.label(
                        egui::RichText::new(assignment_str)
                            .color(assignment_color)
                            .strong()
                            .size(16.0),
                    );
                    ui.label(egui::RichText::new(status).color(status_color));
                    if st.disconnect_count > 0 {
                        ui.label(
                            egui::RichText::new(format!("(drops: {})", st.disconnect_count))
                                .color(egui::Color32::YELLOW)
                                .small(),
                        );
                    }
                });

                if st.connected {
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        // Left Stick
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Left Stick").strong());
                            draw_stick_widget(ui, st.left_stick_x_norm, st.left_stick_y_norm, st.detected.left_stick_active);
                            ui.label(
                                egui::RichText::new(format!("X:{:>6} Y:{:>6}", st.left_stick_x, st.left_stick_y))
                                    .small().monospace()
                            );
                        });

                        ui.add_space(8.0);

                        // Right Stick (usually unused on Joy-Con, but monitor it)
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Right Stick").strong());
                            draw_stick_widget(ui, st.right_stick_x_norm, st.right_stick_y_norm, st.detected.right_stick_active);
                            ui.label(
                                egui::RichText::new(format!("X:{:>6} Y:{:>6}", st.right_stick_x, st.right_stick_y))
                                    .small().monospace()
                            );
                        });

                        ui.add_space(8.0);

                        // Triggers
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Triggers").strong());
                            ui.horizontal(|ui| {
                                ui.label("LT:");
                                ui.add(egui::ProgressBar::new(st.left_trigger_norm).desired_width(80.0));
                                ui.label(egui::RichText::new(format!("{:>3}", st.left_trigger)).monospace());
                            });
                            ui.horizontal(|ui| {
                                ui.label("RT:");
                                ui.add(egui::ProgressBar::new(st.right_trigger_norm).desired_width(80.0));
                                ui.label(egui::RichText::new(format!("{:>3}", st.right_trigger)).monospace());
                            });
                        });

                        ui.add_space(8.0);

                        // Buttons with full bit display
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Buttons").strong());
                            if st.pressed_buttons.is_empty() {
                                ui.label(egui::RichText::new("(none)").weak());
                            } else {
                                ui.label(
                                    egui::RichText::new(st.pressed_buttons.join(" + "))
                                        .color(egui::Color32::from_rgb(120, 255, 120))
                                        .strong()
                                        .monospace(),
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!("Raw: 0x{:04X}  Bin: {:016b}", st.buttons, st.buttons))
                                    .weak().small().monospace()
                            );
                            // Highlight non-standard bits (0x0400, 0x0800) that XInput doesn't normally use
                            let unknown_bits = st.buttons & 0x0C00;
                            if unknown_bits != 0 {
                                ui.label(
                                    egui::RichText::new(format!("UNKNOWN BITS: 0x{:04X}", unknown_bits))
                                        .color(egui::Color32::from_rgb(255, 100, 255))
                                        .strong()
                                        .monospace(),
                                );
                            }
                            let summary = st.detected.summary();
                            ui.label(
                                egui::RichText::new(format!("Seen: {}", summary))
                                    .weak().small()
                            );
                        });
                    });

                    // Stats line
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Packets: {}  |  Updates: {}  |  Disconnects: {}",
                                st.packet_number, st.update_count, st.disconnect_count
                            ))
                            .weak()
                            .small()
                            .monospace(),
                        );
                    });
                } else {
                    // Disconnected
                    if let Some(disc_time) = st.last_disconnect {
                        let ago: u64 = disc_time.elapsed().as_secs();
                        let will_auto = match st.prev_assignment {
                            ControllerAssignment::Left => " (will auto-assign LEFT on reconnect)",
                            ControllerAssignment::Right => " (will auto-assign RIGHT on reconnect)",
                            ControllerAssignment::Unassigned => "",
                        };
                        ui.label(
                            egui::RichText::new(format!("Lost {}s ago. Waiting for reconnect...{}", ago, will_auto))
                                .color(egui::Color32::from_rgb(255, 150, 100))
                        );
                    }
                }
            });
            ui.add_space(4.0);
        }

        // Info section
        if connected_count == 0 {
            ui.add_space(16.0);
            ui.label(egui::RichText::new("No controllers connected.").size(14.0).color(egui::Color32::YELLOW));
            ui.label("Turn on your Legion Go controllers and pair them via Bluetooth.");
            ui.label(egui::RichText::new("Each controller appears as a separate Xbox gamepad.").weak().small());
        }

        // ── WGI section (Windows.Gaming.Input — full data incl triggers) ──
        ui.add_space(8.0);
        ui.separator();
        self.draw_wgi_section(ui);

        // ── Remap section ──────────────────────────────────────────────
        ui.add_space(8.0);
        ui.separator();
        self.draw_remap_section(ui);

        // HID discovery section (collapsed)
        ui.add_space(8.0);
        egui::CollapsingHeader::new("HID Device Discovery").show(ui, |ui| {
            if !self.state.scan_status.is_empty() {
                ui.label(egui::RichText::new(&self.state.scan_status).color(egui::Color32::YELLOW));
            }
            controller_viz::panel(ui, &self.state);
        });

        // Full HID scan section
        ui.add_space(4.0);
        egui::CollapsingHeader::new(format!(
            "All HID Devices ({} total)", self.state.all_hid_devices.len()
        ))
        .default_open(false)
        .show(ui, |ui| {
            if ui.button("Rescan ALL HID").clicked() {
                match crate::hid_layer::enumerate_hidapi_devices(false) {
                    Ok(devs) => {
                        self.state.all_hid_devices = devs;
                    }
                    Err(e) => {
                        tracing::warn!("Full HID scan failed: {}", e);
                    }
                }
            }
            ui.label(
                egui::RichText::new("Gamepad VIDs highlighted: Lenovo(17EF), Microsoft(045E), Nintendo(057E)")
                    .weak().small()
            );
            ui.add_space(4.0);

            // Group by VID for readability
            for (i, dev) in self.state.all_hid_devices.iter().enumerate() {
                let is_gamepad = crate::hid_layer::types::is_gamepad_vid(dev.vendor_id);
                let is_known = crate::hid_layer::types::is_legion_device(dev.vendor_id, dev.product_id);

                let frame_color = if is_known {
                    egui::Color32::from_rgb(50, 150, 50) // green for known
                } else if is_gamepad {
                    egui::Color32::from_rgb(150, 150, 50) // yellow for gamepad VID
                } else {
                    egui::Color32::from_gray(40)
                };

                egui::Frame::new()
                    .stroke(egui::Stroke::new(if is_gamepad { 1.5 } else { 0.5 }, frame_color))
                    .corner_radius(3.0)
                    .inner_margin(4.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("#{:>3}", i + 1))
                                    .monospace().weak()
                            );
                            let vid_label = match dev.vendor_id {
                                0x17EF => "Lenovo",
                                0x045E => "Microsoft",
                                0x057E => "Nintendo",
                                _ => "",
                            };
                            let vid_color = if is_gamepad {
                                egui::Color32::LIGHT_GREEN
                            } else {
                                egui::Color32::GRAY
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "VID:{:04X} PID:{:04X} {}",
                                    dev.vendor_id, dev.product_id, vid_label
                                ))
                                .color(vid_color)
                                .monospace()
                            );

                            let transport = match dev.transport {
                                crate::hid_layer::types::BluetoothType::Classic => "BT",
                                crate::hid_layer::types::BluetoothType::Ble => "BLE",
                                crate::hid_layer::types::BluetoothType::Unknown => "USB",
                            };
                            ui.label(egui::RichText::new(transport).weak());

                            if is_known {
                                ui.label(
                                    egui::RichText::new("[KNOWN]")
                                        .color(egui::Color32::LIGHT_GREEN)
                                        .strong()
                                );
                            }
                        });

                        // Product / manufacturer strings
                        if let Some(ref prod) = dev.product_string {
                            ui.label(
                                egui::RichText::new(format!("  Product: {}", prod))
                                    .small()
                            );
                        }
                        if let Some(ref mfg) = dev.manufacturer_string {
                            ui.label(
                                egui::RichText::new(format!("  Mfg: {}", mfg))
                                    .small().weak()
                            );
                        }

                        // Path (truncated)
                        let path_display = if dev.path.len() > 80 {
                            format!("{}...", &dev.path[..80])
                        } else {
                            dev.path.clone()
                        };
                        ui.label(
                            egui::RichText::new(format!("  {}", path_display))
                                .small().weak().monospace()
                        );
                    });
            }
        });
        }); // end ScrollArea
    }

    fn draw_wgi_section(&self, ui: &mut egui::Ui) {
        let wgi_count = self.wgi_reader.connected_count();
        ui.horizontal(|ui| {
            ui.heading("WGI Gamepads");
            ui.label(
                egui::RichText::new(format!("{} connected", wgi_count))
                    .color(if wgi_count > 0 { egui::Color32::LIGHT_GREEN } else { egui::Color32::GRAY })
            );
            ui.label(
                egui::RichText::new("(Windows.Gaming.Input — full data with analog triggers)")
                    .weak().small()
            );
        });

        if wgi_count == 0 {
            ui.label(egui::RichText::new("No WGI gamepads detected.").weak());
            return;
        }

        ui.horizontal(|ui| {
            for i in 0..wgi_count.min(4) {
                if let Some(state_lock) = self.wgi_reader.state(i) {
                    let st = state_lock.read();
                    if !st.connected {
                        continue;
                    }

                    let frame_color = egui::Color32::from_rgb(80, 60, 150);
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(1.5, frame_color))
                        .corner_radius(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("WGI #{}", i))
                                    .strong().size(14.0)
                            );
                            if st.vid != 0 {
                                ui.label(
                                    egui::RichText::new(format!("VID:{:04X} PID:{:04X}", st.vid, st.pid))
                                        .monospace().weak().small()
                                );
                            }
                            if !st.display_name.is_empty() {
                                ui.label(
                                    egui::RichText::new(&st.display_name).weak().small()
                                );
                            }

                            ui.add_space(4.0);

                            // Sticks
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("LS").small().strong());
                                    draw_stick_widget(ui, st.left_stick_x as f32, st.left_stick_y as f32,
                                        st.left_stick_x.abs() > 0.05 || st.left_stick_y.abs() > 0.05);
                                    ui.label(
                                        egui::RichText::new(format!("{:.2},{:.2}", st.left_stick_x, st.left_stick_y))
                                            .monospace().small()
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("RS").small().strong());
                                    draw_stick_widget(ui, st.right_stick_x as f32, st.right_stick_y as f32,
                                        st.right_stick_x.abs() > 0.05 || st.right_stick_y.abs() > 0.05);
                                    ui.label(
                                        egui::RichText::new(format!("{:.2},{:.2}", st.right_stick_x, st.right_stick_y))
                                            .monospace().small()
                                    );
                                });
                            });

                            // Triggers — the key feature!
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("LT:").small());
                                ui.add(egui::ProgressBar::new(st.left_trigger as f32).desired_width(80.0));
                                ui.label(
                                    egui::RichText::new(format!("{:.3}", st.left_trigger))
                                        .monospace().small()
                                        .color(if st.left_trigger > 0.05 { egui::Color32::LIGHT_GREEN } else { egui::Color32::GRAY })
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("RT:").small());
                                ui.add(egui::ProgressBar::new(st.right_trigger as f32).desired_width(80.0));
                                ui.label(
                                    egui::RichText::new(format!("{:.3}", st.right_trigger))
                                        .monospace().small()
                                        .color(if st.right_trigger > 0.05 { egui::Color32::LIGHT_GREEN } else { egui::Color32::GRAY })
                                );
                            });

                            // Buttons
                            ui.add_space(2.0);
                            if st.pressed_buttons.is_empty() {
                                ui.label(egui::RichText::new("Buttons: (none)").weak().small());
                            } else {
                                ui.label(
                                    egui::RichText::new(format!("Btn: {}", st.pressed_buttons.join("+")))
                                        .color(egui::Color32::from_rgb(180, 150, 255))
                                        .monospace().small()
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!("0x{:08X}", st.buttons))
                                    .monospace().weak().small()
                            );

                            // Raw axes (for debugging)
                            if !st.raw_axes.is_empty() {
                                let axes_str: Vec<String> = st.raw_axes.iter()
                                    .enumerate()
                                    .map(|(j, &v)| format!("{}:{:.2}", j, v))
                                    .collect();
                                ui.label(
                                    egui::RichText::new(format!("Raw: {}", axes_str.join(" ")))
                                        .monospace().weak().small()
                                );
                            }

                            ui.label(
                                egui::RichText::new(format!("Updates: {}", st.update_count))
                                    .weak().small()
                            );
                        });
                }
            }
        });
    }

    fn draw_remap_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Joy-Con Remap");
            ui.checkbox(&mut self.remap_enabled, "Enabled");
        });

        if !self.remap_enabled {
            ui.label(egui::RichText::new("Remapping disabled — raw XInput pass-through.").weak());
            return;
        }

        // Remap settings
        egui::CollapsingHeader::new("Remap Settings")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Left stick rotation:");
                    for rot in &StickRotation::ALL {
                        if ui.selectable_label(
                            self.remap_left.stick_rotation == *rot,
                            rot.label(),
                        ).clicked() {
                            self.remap_left.stick_rotation = *rot;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Right stick rotation:");
                    for rot in &StickRotation::ALL {
                        if ui.selectable_label(
                            self.remap_right.stick_rotation == *rot,
                            rot.label(),
                        ).clicked() {
                            self.remap_right.stick_rotation = *rot;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Reset to defaults").clicked() {
                        self.remap_left = RemapProfile::legion_go2_left();
                        self.remap_right = RemapProfile::legion_go2_right();
                    }
                    if ui.button("No remap (identity)").clicked() {
                        self.remap_left = RemapProfile::identity();
                        self.remap_right = RemapProfile::identity();
                    }
                });
            });

        ui.add_space(4.0);

        // Show remapped per-controller states side by side
        ui.horizontal(|ui| {
            // Left remapped
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Left (remapped)").strong().color(egui::Color32::LIGHT_GREEN));
                if let Some(ref l) = self.remapped_left {
                    self.draw_remapped_state(ui, l);
                } else {
                    ui.label(egui::RichText::new("Not assigned").weak());
                }
            });

            ui.separator();

            // Right remapped
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Right (remapped)").strong().color(egui::Color32::LIGHT_BLUE));
                if let Some(ref r) = self.remapped_right {
                    self.draw_remapped_state(ui, r);
                } else {
                    ui.label(egui::RichText::new("Not assigned").weak());
                }
            });

            ui.separator();

            // Aggregated output
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Aggregated Output").strong().color(egui::Color32::from_rgb(255, 200, 100)));
                let a = &self.aggregated;
                ui.horizontal(|ui| {
                    ui.label("LS:");
                    draw_stick_widget(
                        ui,
                        normalize_i16(a.left_stick_x),
                        normalize_i16(a.left_stick_y),
                        a.left_stick_x != 0 || a.left_stick_y != 0,
                    );
                    ui.label("RS:");
                    draw_stick_widget(
                        ui,
                        normalize_i16(a.right_stick_x),
                        normalize_i16(a.right_stick_y),
                        a.right_stick_x != 0 || a.right_stick_y != 0,
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("LT:");
                    ui.add(egui::ProgressBar::new(a.left_trigger as f32 / 255.0).desired_width(80.0));
                    ui.label("RT:");
                    ui.add(egui::ProgressBar::new(a.right_trigger as f32 / 255.0).desired_width(80.0));
                });
                let btn_names = remap::decode_buttons(a.buttons);
                if btn_names.is_empty() {
                    ui.label(egui::RichText::new("Buttons: (none)").weak());
                } else {
                    ui.label(
                        egui::RichText::new(format!("Buttons: {}", btn_names.join(" + ")))
                            .color(egui::Color32::from_rgb(255, 200, 100))
                            .monospace(),
                    );
                }
            });
        });
    }

    fn draw_remapped_state(&self, ui: &mut egui::Ui, state: &RemappedState) {
        // Stick
        draw_stick_widget(ui, state.stick_x_norm, state.stick_y_norm, state.stick_x != 0 || state.stick_y != 0);
        ui.label(
            egui::RichText::new(format!("X:{:>6} Y:{:>6}", state.stick_x, state.stick_y))
                .small()
                .monospace(),
        );
        // Triggers
        ui.horizontal(|ui| {
            ui.label("LT:");
            ui.add(egui::ProgressBar::new(state.left_trigger_norm).desired_width(60.0));
            ui.label(egui::RichText::new(format!("{:>3}", state.left_trigger)).monospace().small());
        });
        ui.horizontal(|ui| {
            ui.label("RT:");
            ui.add(egui::ProgressBar::new(state.right_trigger_norm).desired_width(60.0));
            ui.label(egui::RichText::new(format!("{:>3}", state.right_trigger)).monospace().small());
        });
        // Buttons
        let btn_names = remap::decode_buttons(state.buttons);
        if btn_names.is_empty() {
            ui.label(egui::RichText::new("(none)").weak());
        } else {
            ui.label(
                egui::RichText::new(btn_names.join(" + "))
                    .color(egui::Color32::from_rgb(120, 255, 120))
                    .monospace()
                    .small(),
            );
        }
        ui.label(
            egui::RichText::new(format!("Raw btn: 0x{:04X}", state.buttons))
                .weak()
                .small()
                .monospace(),
        );
    }

    fn draw_debug_tab(&self, ui: &mut egui::Ui) {
        ui.heading("Debug");

        ui.label(format!(
            "ViGEm: {}",
            if self.state.vigem_connected { "connected" } else { "not connected" }
        ));

        ui.add_space(8.0);
        ui.label(egui::RichText::new("XInput Slots").strong());

        for i in 0..4 {
            let st = self.xinput_reader.state(i).read();
            ui.group(|ui| {
                ui.label(format!(
                    "Slot {}: {} | Assignment: {:?} | Packets: {} | Updates: {} | Disconnects: {}",
                    i,
                    if st.connected { "ON" } else { "OFF" },
                    st.assignment,
                    st.packet_number,
                    st.update_count,
                    st.disconnect_count,
                ));
                if st.connected {
                    ui.label(
                        egui::RichText::new(format!(
                            "  LS:({:>6},{:>6}) RS:({:>6},{:>6}) LT:{:>3} RT:{:>3} Btn:0x{:04X} [{}]",
                            st.left_stick_x,
                            st.left_stick_y,
                            st.right_stick_x,
                            st.right_stick_y,
                            st.left_trigger,
                            st.right_trigger,
                            st.buttons,
                            st.pressed_buttons.join("+"),
                        )).monospace()
                    );
                }
            });
        }

        // HID discovery details
        ui.add_space(8.0);
        ui.label(egui::RichText::new("HID Discovery").strong());
        for dev in &self.state.discovered_devices {
            ui.label(format!(
                "VID:{:04X} PID:{:04X} Serial:{} Transport:{:?} Path:{}",
                dev.vendor_id,
                dev.product_id,
                dev.serial_number.as_deref().unwrap_or("?"),
                dev.transport,
                &dev.path[..dev.path.len().min(60)],
            ));
        }

        // WGI info
        ui.add_space(8.0);
        ui.label(egui::RichText::new("WGI (Windows.Gaming.Input)").strong());
        ui.label(format!("  Connected gamepads: {}", self.wgi_reader.connected_count()));
        for i in 0..self.wgi_reader.connected_count().min(4) {
            if let Some(sl) = self.wgi_reader.state(i) {
                let st = sl.read();
                if st.connected {
                    ui.label(format!(
                        "  WGI#{} VID:{:04X} PID:{:04X} '{}' | LT:{:.3} RT:{:.3} | Btn:0x{:08X} [{}]",
                        i, st.vid, st.pid, st.display_name,
                        st.left_trigger, st.right_trigger,
                        st.buttons, st.pressed_buttons.join("+"),
                    ));
                }
            }
        }

        // Info
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Notes").strong());
        ui.colored_label(egui::Color32::YELLOW,
            "Controllers are detected as Nintendo Joy-Con by the system!");
        ui.label("XInput driver (xinputhid.inf) applies Joy-Con horizontal mode mapping:");
        ui.label("  - Stick rotated 90 deg (CW for left, CCW for right)");
        ui.label("  - Left: D-pad -> ABXY (90 deg CCW rotation)");
        ui.label("  - Both sticks -> XInput Left Stick only. Right Stick axes unused.");
        ui.label("  - Physical triggers (LT/RT) NOT accessible via XInput (Joy-Con has no analog triggers)");
        ui.colored_label(egui::Color32::LIGHT_GREEN,
            "WGI (Windows.Gaming.Input) API provides analog trigger data!");
        ui.label("  - WGI sees 6 axes and 14 buttons per controller");
        ui.label("  - LT/RT available as 0.0..1.0 float via WGI Gamepad API");
    }
}

fn normalize_i16(val: i16) -> f32 {
    if val >= 0 {
        val as f32 / 32767.0
    } else {
        val as f32 / 32768.0
    }
}

/// Draw a small stick position widget (circle with dot).
fn draw_stick_widget(ui: &mut egui::Ui, x: f32, y: f32, active: bool) {
    let size = 64.0;
    let (response, painter) = ui.allocate_painter(
        egui::Vec2::new(size, size),
        egui::Sense::hover(),
    );
    let center = response.rect.center();
    let radius = size / 2.0 - 2.0;

    let circle_color = if active { egui::Color32::GRAY } else { egui::Color32::from_gray(50) };
    let cross_color = if active { egui::Color32::from_gray(60) } else { egui::Color32::from_gray(35) };
    let dot_color = if active { egui::Color32::LIGHT_GREEN } else { egui::Color32::from_gray(80) };

    // Background circle
    painter.circle_stroke(center, radius, egui::Stroke::new(1.5, circle_color));

    // Cross
    painter.line_segment(
        [center - egui::Vec2::new(radius, 0.0), center + egui::Vec2::new(radius, 0.0)],
        egui::Stroke::new(0.5, cross_color),
    );
    painter.line_segment(
        [center - egui::Vec2::new(0.0, radius), center + egui::Vec2::new(0.0, radius)],
        egui::Stroke::new(0.5, cross_color),
    );

    // Stick position dot (note: Y is inverted for display)
    let dot_x = center.x + x * (radius - 4.0);
    let dot_y = center.y - y * (radius - 4.0);
    painter.circle_filled(
        egui::Pos2::new(dot_x, dot_y),
        if active { 5.0 } else { 3.0 },
        dot_color,
    );
}
