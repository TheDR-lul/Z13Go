//! HID device discovery panel (used inside collapsible section).

use crate::app::AppState;
use crate::hid_layer::types::BluetoothType;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, state: &AppState) {
    if !state.discovered_devices.is_empty() {
        for (i, dev) in state.discovered_devices.iter().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("#{}", i + 1));
                    ui.label(format!("VID:{:04X} PID:{:04X}", dev.vendor_id, dev.product_id));
                    let transport = match dev.transport {
                        BluetoothType::Classic => "BT Classic",
                        BluetoothType::Ble => "BT LE",
                        BluetoothType::Unknown => "USB/Unknown",
                    };
                    ui.label(transport);
                });
                if let Some(ref prod) = dev.product_string {
                    ui.label(format!("  Product: {}", prod));
                }
                if let Some(ref mfg) = dev.manufacturer_string {
                    ui.label(format!("  Manufacturer: {}", mfg));
                }
                if let Some(ref serial) = dev.serial_number {
                    ui.label(format!("  Serial: {}", serial));
                }
                ui.label(egui::RichText::new(format!("  Path: {}", dev.path)).weak().small());
            });
        }
    } else {
        ui.label("No Legion HID devices found.");
    }
}
