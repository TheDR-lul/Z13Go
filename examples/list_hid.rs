//! List all HID devices via hidapi and highlight potential Legion controllers.

fn main() {
    let api = hidapi::HidApi::new().expect("hidapi init failed");
    println!("=== All HID devices visible to hidapi ===\n");
    let mut count = 0;
    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let path = info.path().to_string_lossy();
        let product = info.product_string().unwrap_or("(none)");
        let mfg = info.manufacturer_string().unwrap_or("(none)");
        let serial = info.serial_number().unwrap_or("(none)");
        let usage_page = info.usage_page();
        let usage = info.usage();

        // Highlight potential Legion / Xbox controllers
        let marker = if vid == 0x045E && pid == 0x02E0 {
            " <<< XBOX BT (possible Legion)"
        } else if vid == 0x17EF {
            " <<< LENOVO"
        } else {
            ""
        };

        println!(
            "#{:3} VID:{:04X} PID:{:04X} UsagePage:{:04X} Usage:{:04X}{}",
            count, vid, pid, usage_page, usage, marker
        );
        println!("     Product:      {}", product);
        println!("     Manufacturer: {}", mfg);
        println!("     Serial:       {}", serial);
        println!("     Path:         {}", path);
        println!();
        count += 1;
    }
    println!("Total: {} HID devices", count);
}
