use ares_core::{CreatePrinterPresetsRequest, PrinterCreateInput, create_printer_presets};
use serde_json::json;

use super::{catalog, nozzle_input};

fn create_machine(catalog: &str, input: PrinterCreateInput) -> serde_json::Value {
    let result = create_printer_presets(
        catalog,
        &CreatePrinterPresetsRequest {
            input,
            base_printer: "Acme M 0.4 nozzle".into(),
            filament_sources: vec!["Acme PLA @Acme M 0.4 nozzle".into()],
            process_sources: vec!["0.20mm Standard @Acme M 0.4 nozzle".into()],
            process_template: true,
            force_rewritten: false,
            force_filament: false,
            force_process: false,
            timestamp: "2026-01-01 00:00:00".into(),
        },
    )
    .unwrap();
    result
        .presets
        .into_iter()
        .find(|preset| preset.kind == "machine")
        .expect("machine preset")
        .document
}

#[test]
fn printer_creation_writes_custom_bed_files_and_nozzle_copies_source() {
    let catalog = catalog();
    let mut input = nozzle_input();
    input.bed_custom_model = "0011223344556677/bed.stl".into();
    input.bed_custom_texture = "0011223344556677/bed.svg".into();
    let document = create_machine(&catalog, input);
    assert_eq!(document["bed_custom_model"], "0011223344556677/bed.stl");
    assert_eq!(document["bed_custom_texture"], "0011223344556677/bed.svg");

    let mut nozzle = nozzle_input();
    nozzle.create_nozzle = true;
    nozzle.vendor = String::new();
    nozzle.model = String::new();
    nozzle.nozzle = "0.8".into();
    nozzle.bed_custom_model = "other/x.stl".into();
    nozzle.bed_custom_texture = "other/y.svg".into();
    let copied = create_machine(&catalog, nozzle);
    assert_eq!(copied["bed_custom_model"], "src/a.stl");
    assert_eq!(copied["bed_custom_texture"], "src/b.svg");
}

#[test]
fn nozzle_creation_uses_page2_as_base_and_page1_for_model_and_bed() {
    let catalog = catalog();
    let mut input = nozzle_input();
    input.create_nozzle = true;
    input.source_printer = "Acme One 0.4 nozzle".into();
    input.nozzle = "0.6".into();
    let result = create_printer_presets(
        &catalog,
        &CreatePrinterPresetsRequest {
            input,
            base_printer: "Creality Ender-3 0.4 nozzle".into(),
            filament_sources: vec![],
            process_sources: vec![],
            process_template: false,
            force_rewritten: false,
            force_filament: false,
            force_process: false,
            timestamp: "2026_12_30_05_00_00".into(),
        },
    )
    .unwrap();
    let document = result.presets[0].document.clone();
    assert_eq!(result.presets[0].name, "Acme One 0.6 nozzle");
    assert_eq!(document["printer_model"], "Acme One");
    assert_eq!(
        document["printable_area"],
        json!(["0x0", "150x0", "150x150", "0x150"])
    );
    assert_eq!(document["printable_height"], "120");
    assert_eq!(document["bed_custom_model"], "0011/one.stl");
    assert_eq!(document["bed_custom_texture"], "0011/one.svg");
    assert_eq!(document["nozzle_diameter"], json!(["0.6", "0.6"]));
    assert_eq!(document["machine_start_gcode"], "ENDER");
}
