//! Raw hex monitor panel.
//! Note: With XInput driver, raw HID reports are not available.
//! This panel will show XInput raw data instead.

use crate::app::AppState;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, _state: &AppState) {
    ui.heading("Hex Monitor");
    ui.label("Raw HID reports are not available (XInput driver has exclusive access).");
    ui.label("XInput data is shown on the Controllers and Debug tabs.");
}
