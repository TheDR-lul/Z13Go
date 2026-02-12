//! Learning mode: map unknown usages to actions.

use crate::app::AppState;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, _state: &AppState) {
    ui.heading("Learning mode");
    ui.label("When an unknown usage is detected, press or move the input to classify it. Mapping will be saved to the profile.");
}
