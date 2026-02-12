//! HID descriptor tree viewer.

use crate::app::AppState;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, _state: &AppState) {
    ui.heading("HID Report Descriptor");
    ui.label("Select a device to view its descriptor tree.");
}
