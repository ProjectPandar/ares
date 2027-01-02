use ares_core::PresetCatalogHandle;
use serde_json::{Value, json};

fn add(catalog: &mut PresetCatalogHandle, mut preset: Value) {
    preset["instantiation"] = json!("true");
    preset["version"] = json!("2.5.5.0");
    let key = match preset["type"].as_str().unwrap() {
        "machine" => "printer_settings_id",
        "process" => "print_settings_id",
        _ => "filament_settings_id",
    };
    preset[key] = preset["name"].clone();
    catalog
        .add_import(preset.to_string().as_bytes(), "witness.json")
        .unwrap();
}

fn catalog() -> PresetCatalogHandle {
    let mut catalog = PresetCatalogHandle::new();
    for machine in ["Acme M 0.4 nozzle", "Acme M 0.6 nozzle"] {
        add(
            &mut catalog,
            json!({
                "type": "machine", "name": machine, "from": "User",
                "printer_model": "Acme M", "printer_technology": "FFF",
                "nozzle_diameter": [machine.split(' ').nth(2).unwrap()]
            }),
        );
    }
    for filament in [
        json!({
            "type": "filament", "name": "Named PLA @Acme M 0.4 nozzle", "from": "User",
            "inherits": "", "filament_id": "GFN1", "filament_vendor": ["Acme"],
            "filament_type": ["PLA"], "compatible_printers": []
        }),
        json!({
            "type": "filament", "name": "Unnamed PLA", "from": "User",
            "inherits": "", "filament_id": "GFU1", "filament_vendor": ["Acme"],
            "filament_type": ["PLA"]
        }),
        json!({
            "type": "filament", "name": "Trailing PLA @", "from": "User",
            "inherits": "", "filament_id": "GFT1", "filament_vendor": ["Acme"],
            "filament_type": ["PLA"], "compatible_printers": []
        }),
        json!({
            "type": "filament", "name": "Child PLA @Acme M 0.4 nozzle", "from": "User",
            "inherits": "Unnamed PLA", "filament_id": "GFCHILD", "filament_vendor": ["Acme"],
            "filament_type": ["PLA"], "compatible_printers": []
        }),
    ] {
        add(&mut catalog, filament);
    }
    catalog
}

fn compatible_filaments(catalog: &PresetCatalogHandle, printer: &str) -> Vec<String> {
    let filtered = serde_json::to_value(catalog.filter_compatible(printer, None).unwrap()).unwrap();
    serde_json::from_value(filtered["filaments"].clone()).unwrap()
}

#[test]
fn user_root_empty_compatible_printers_uses_the_printer_after_at() {
    let catalog = catalog();
    assert!(
        compatible_filaments(&catalog, "Acme M 0.4 nozzle")
            .contains(&"Named PLA @Acme M 0.4 nozzle".to_owned())
    );
    assert!(
        !compatible_filaments(&catalog, "Acme M 0.6 nozzle")
            .contains(&"Named PLA @Acme M 0.4 nozzle".to_owned())
    );
}

#[test]
fn user_root_without_printer_suffix_stays_compatible_with_every_printer() {
    let catalog = catalog();
    for printer in ["Acme M 0.4 nozzle", "Acme M 0.6 nozzle"] {
        let filaments = compatible_filaments(&catalog, printer);
        assert!(filaments.contains(&"Unnamed PLA".to_owned()), "{printer}");
        assert!(
            filaments.contains(&"Trailing PLA @".to_owned()),
            "{printer}"
        );
    }
}

#[test]
fn user_child_empty_compatible_printers_is_not_rewritten_from_its_name() {
    let catalog = catalog();
    for printer in ["Acme M 0.4 nozzle", "Acme M 0.6 nozzle"] {
        assert!(
            compatible_filaments(&catalog, printer)
                .contains(&"Child PLA @Acme M 0.4 nozzle".to_owned()),
            "{printer}"
        );
    }
}

#[test]
fn custom_filament_list_hides_system_generic_and_marks_base_ids() {
    let json = json!({"vendors":[],"imports":[{"profiles":[
        {"type":"filament","name":"Own PLA @Acme M 0.4 nozzle","from":"User","inherits":"","filament_id":"POWN1","filament_vendor":["Acme"],"filament_type":["PLA"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Own PLA @Acme M 0.4 nozzle"]},
        {"type":"filament","name":"Generic PLA @Acme M 0.4 nozzle","from":"User","inherits":"","filament_id":"PGEN","filament_vendor":["Generic"],"filament_type":["PLA"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Generic PLA @Acme M 0.4 nozzle"]},
        {"type":"filament","name":"Needs Base @Acme M 0.4 nozzle","from":"User","inherits":"","filament_id":"PBASE","base_id":"PBASE0","filament_vendor":["Acme"],"filament_type":["PLA"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["Needs Base @Acme M 0.4 nozzle"]},
        {"type":"filament","name":"No Id @Acme M 0.4 nozzle","from":"User","inherits":"","filament_id":"null","filament_vendor":["Acme"],"filament_type":["PLA"],"version":"2.5.5.0","instantiation":"true","filament_settings_id":["No Id @Acme M 0.4 nozzle"]}
    ]}]}).to_string();
    let rows = ares_core::update_custom_filaments(&json).unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| (r.name.as_str(), r.id.as_str()))
            .collect::<Vec<_>>(),
        [
            ("No Id", "null"),
            ("Own PLA", "POWN1"),
            ("[Action Required] Needs Base", "PBASE"),
            ("[Action Required]", "null"),
        ]
    );
}
