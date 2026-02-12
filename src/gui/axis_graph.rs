//! Real-time axis graph (placeholder - main viz is in app.rs now).

use crate::app::AppState;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, _state: &AppState) {
    ui.label(egui::RichText::new("Axis graphs are shown on the Controllers tab.").weak());
}
