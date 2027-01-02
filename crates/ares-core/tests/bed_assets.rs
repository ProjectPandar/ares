//! Bed asset selection: system/inherited/custom model and texture lookup,
//! vendor order, BBL flags and printable-area comparison.

use ares_core::{BedAssets, BedFile, ConfigOverrides};
use serde_json::{Value, json};

fn vendor(id: &str, model: Value, machine: Value) -> Value {
    json!({
        "id": id,
        "index": {
            "name": id,
            "machine_model_list": [{"name": model["name"].as_str().unwrap(), "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}]
        },
        "files": {
            "model.json": model,
            "machine.json": machine
        }
    })
}

fn catalog() -> String {
    let bbl_model = json!({
        "name": "X1", "model_id": "BL-P001", "nozzle_diameter": "0.4",
        "bed_model": "bbl.stl", "bed_texture": "logo.svg"
    });
    let bbl_machine = json!({
        "type": "machine", "name": "BBL Printer", "from": "system", "instantiation": "true",
        "printer_model": "X1", "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
        "printable_area": ["0x0", "256x0", "256x256", "0x256"]
    });
    let zeta_model = json!({
        "name": "X1", "model_id": "Z1", "nozzle_diameter": "0.4",
        "bed_model": "zeta.stl", "bed_texture": "zeta.svg"
    });
    let zeta_machine = json!({
        "type": "machine", "name": "Zeta Printer", "from": "system", "instantiation": "true",
        "printer_model": "X1", "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
        "printable_area": ["0x0", "256x0", "256x256", "0x256"]
    });
    let acme_model = json!({
        "name": "A1", "model_id": "A1", "nozzle_diameter": "0.4",
        "bed_model": "acme.stl", "bed_texture": "acme.svg"
    });
    let acme_machine = json!({
        "type": "machine", "name": "Acme Printer", "from": "system", "instantiation": "true",
        "printer_model": "A1", "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
        "printable_area": ["0x0", "200x0", "200x200", "0x200"]
    });
    let imports = json!([{
        "profiles": [
            {"type": "machine", "name": "User Equal", "from": "User", "version": "2.5.5.0",
             "inherits": "BBL Printer", "printer_settings_id": "User Equal"},
            {"type": "machine", "name": "User Parent Fallback", "from": "User", "version": "2.5.5.0",
             "inherits": "BBL Printer", "printer_settings_id": "User Parent Fallback",
             "printer_model": ""},
            {"type": "machine", "name": "User Area Changed", "from": "User", "version": "2.5.5.0",
             "inherits": "BBL Printer", "printer_settings_id": "User Area Changed",
             "printer_model": "",
             "printable_area": ["0x0", "200x0", "200x150", "0x150"]},
            {"type": "machine", "name": "User Model Changed", "from": "User", "version": "2.5.5.0",
             "inherits": "BBL Printer", "printer_settings_id": "User Model Changed",
             "printer_model": "A1"}
        ]
    }]);
    json!({
        "vendors": [
            vendor("Zeta", zeta_model, zeta_machine),
            vendor("BBL", bbl_model, bbl_machine),
            vendor("Acme", acme_model, acme_machine)
        ],
        "imports": imports
    })
    .to_string()
}

fn assets(name: &str, edits: Value) -> BedAssets {
    let overrides = ConfigOverrides::from_json(edits.to_string().as_bytes()).unwrap();
    ares_core::bed_assets(&catalog(), name, &overrides, "Cool Plate").unwrap()
}

fn vendor_file(vendor: &str, file: &str) -> Option<BedFile> {
    Some(BedFile::Vendor {
        vendor: vendor.to_owned(),
        file: file.to_owned(),
    })
}

#[test]
fn system_printer_uses_its_own_vendor_and_bbl_flags() {
    let bbl = assets("BBL Printer", json!({}));
    assert_eq!(bbl.model, vendor_file("BBL", "bbl.stl"));
    assert_eq!(bbl.texture, vendor_file("BBL", "logo.svg"));
    assert!(bbl.bed_type_logo);
    assert!(bbl.cali_lines);

    let acme = assets("Acme Printer", json!({}));
    assert_eq!(acme.model, vendor_file("Acme", "acme.stl"));
    assert_eq!(acme.texture, vendor_file("Acme", "acme.svg"));
    assert!(!acme.bed_type_logo);
    assert!(!acme.cali_lines);
}

#[test]
fn user_inherits_uses_model_name_and_texture_name_or_id_last_vendor_wins() {
    let equal = assets("User Equal", json!({}));
    assert_eq!(equal.model, vendor_file("Zeta", "zeta.stl"));
    assert_eq!(equal.texture, vendor_file("Zeta", "zeta.svg"));
    assert!(equal.bed_type_logo);
    assert!(equal.cali_lines);

    let changed = assets("User Model Changed", json!({}));
    assert_eq!(changed.model, vendor_file("Acme", "acme.stl"));
    assert_eq!(changed.texture, vendor_file("Acme", "acme.svg"));
    assert!(!changed.bed_type_logo);
    assert!(!changed.cali_lines);
}

#[test]
fn user_parent_walk_checks_printable_area_but_texture_has_no_parent_walk() {
    let fallback = assets("User Parent Fallback", json!({}));
    assert_eq!(fallback.model, vendor_file("BBL", "bbl.stl"));
    assert_eq!(fallback.texture, None);
    assert!(!fallback.bed_type_logo);

    let changed = assets("User Area Changed", json!({}));
    assert_eq!(changed.model, None);
    assert_eq!(changed.texture, None);
}

#[test]
fn custom_files_replace_computed_files_and_check_only_suffix() {
    let custom = assets(
        "BBL Printer",
        json!({"bed_custom_model": "custom.STL", "bed_custom_texture": "custom.PNG"}),
    );
    assert_eq!(
        custom.model,
        Some(BedFile::Custom {
            value: "custom.STL".to_owned()
        })
    );
    assert_eq!(
        custom.texture,
        Some(BedFile::Custom {
            value: "custom.PNG".to_owned()
        })
    );

    let invalid = assets(
        "BBL Printer",
        json!({"bed_custom_model": "custom.obj", "bed_custom_texture": "custom.jpg"}),
    );
    assert_eq!(invalid.model, None);
    assert_eq!(invalid.texture, None);

    let smaller_list = assets(
        "BBL Printer",
        json!({"printable_area": ["0x0", "200x0", "200x200", "0x200"]}),
    );
    let smaller_text = assets(
        "BBL Printer",
        json!({"printable_area": "0x0,200x0,200x200,0x200"}),
    );
    assert_eq!(smaller_text, smaller_list);

    let edited = assets(
        "BBL Printer",
        json!({"printable_area": ["256x0", "0x0", "0x256", "256x256"]}),
    );
    assert_eq!(edited.model, None);
    assert_eq!(edited.texture, vendor_file("BBL", "logo.svg"));

    let smaller = assets(
        "BBL Printer",
        json!({"printable_area": ["0x0", "200x0", "200x200", "0x200"]}),
    );
    assert_eq!(smaller.model, None);
    assert_eq!(smaller.texture, vendor_file("BBL", "logo.svg"));
    assert!(smaller.bed_type_logo);
    assert!(smaller.cali_lines);

    let edited_model = assets("User Equal", json!({"printer_model": "A1"}));
    assert_eq!(edited_model.model, vendor_file("Zeta", "zeta.stl"));
    assert_eq!(edited_model.texture, vendor_file("Zeta", "zeta.svg"));
    assert!(!edited_model.bed_type_logo);
    assert!(!edited_model.cali_lines);

    let edited_user_area = assets(
        "User Equal",
        json!({"printable_area": ["0x0", "200x0", "200x200", "0x200"]}),
    );
    assert_eq!(edited_user_area.model, None);
    assert_eq!(edited_user_area.texture, vendor_file("Zeta", "zeta.svg"));
}
