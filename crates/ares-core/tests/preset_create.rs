use ares_core::{
    CloneFilamentPresetsRequest, FilamentCloneSource, FilamentCreateInput,
    clone_presets_for_filament, filament_create_choices, filament_create_id, filament_create_plan,
};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "machine", "name": "Acme M 0.4 nozzle", "printer_settings_id": "Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]},
        {"type": "machine", "name": "Acme M 0.6 nozzle", "printer_settings_id": "Acme M 0.6 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.6", "nozzle_diameter": ["0.6"]},
        {"type": "filament", "name": "Acme PLA Pro @Acme M 0.4 nozzle", "filament_settings_id": ["Acme PLA Pro @Acme M 0.4 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_id": "GFAC01", "filament_vendor": ["Acme"], "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.4 nozzle"]},
        {"type": "filament", "name": "Basic PLA @Acme M 0.6 nozzle", "filament_settings_id": ["Basic PLA @Acme M 0.6 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_id": "GFAC02", "filament_vendor": ["Acme"], "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.6 nozzle"]},
        {"type": "filament", "name": "Child PLA @Acme M 0.4 nozzle", "filament_settings_id": ["Child PLA @Acme M 0.4 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "Acme PLA Pro @Acme M 0.4 nozzle", "filament_id": "GFAC01", "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.4 nozzle"]}
    ]}]})
    .to_string()
}

#[test]
fn filament_plan_validates_and_names_like_the_dialog() {
    let input = FilamentCreateInput {
        vendor: " Acme ".into(),
        custom_vendor: true,
        filament_type: "PLA-AERO".into(),
        serial: " Pro ".into(),
        has_selection: true,
    };
    let plan = filament_create_plan(&catalog(), &input).unwrap();
    assert_eq!(plan.vendor, "Acme");
    assert_eq!(plan.serial, "Pro");
    assert_eq!(plan.preset_name, "Acme PLA Aero Pro");
    assert!(!plan.alias_exists);
    let err = |input: FilamentCreateInput| {
        filament_create_plan(&catalog(), &input)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        err(FilamentCreateInput {
            vendor: "".into(),
            custom_vendor: false,
            filament_type: "PLA".into(),
            serial: "S".into(),
            has_selection: true
        }),
        "Vendor is not selected; please reselect vendor."
    );
    assert_eq!(
        err(FilamentCreateInput {
            vendor: "Bambu".into(),
            custom_vendor: true,
            filament_type: "PLA".into(),
            serial: "S".into(),
            has_selection: true
        }),
        "\"Bambu\" or \"Generic\" cannot be used as a Vendor for custom filaments."
    );
    assert_eq!(
        err(FilamentCreateInput {
            vendor: "@".into(),
            custom_vendor: true,
            filament_type: "PLA".into(),
            serial: "S".into(),
            has_selection: true
        }),
        "There may be disallowed characters in the vendor or serial input of the filament. Please delete and re-enter."
    );
    assert_eq!(
        err(FilamentCreateInput {
            vendor: "Acme".into(),
            custom_vendor: true,
            filament_type: "PLA".into(),
            serial: "S".into(),
            has_selection: false
        }),
        "You have not selected a printer or preset yet. Please select at least one."
    );
}

#[test]
fn filament_id_uses_md5_prefix_and_timestamp_on_collision() {
    let input = catalog();
    assert_eq!(
        filament_create_id(&input, "Acme PLA Pro", "2026_12_30_04_00_00").unwrap(),
        "GFAC01"
    );
    assert_eq!(
        filament_create_id(&input, "Acme PLA New", "2026_12_30_04_00_00").unwrap(),
        "Pd0a6a2d"
    );
    let collision = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "filament", "name": "Other PLA @Acme M 0.4 nozzle", "filament_settings_id": ["Other PLA @Acme M 0.4 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_id": "Pd0a6a2d", "filament_vendor": ["Acme"], "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.4 nozzle"]}
    ]}]}).to_string();
    assert_eq!(
        filament_create_id(&collision, "Acme PLA New", "2026_12_30_04_00_00").unwrap(),
        "Pfeb6d95"
    );
}

#[test]
fn choices_exclude_inherited_base_entries_and_sort_nozzles() {
    let choices = filament_create_choices(&catalog(), "PLA").unwrap();
    assert_eq!(choices.types, ["PLA"]);
    assert_eq!(
        choices
            .base
            .iter()
            .map(|entry| (
                entry.label.as_str(),
                entry.filament_id.as_str(),
                entry.printers.len()
            ))
            .collect::<Vec<_>>(),
        [("Acme PLA Pro", "GFAC01", 1), ("Basic PLA", "GFAC02", 1)]
    );
    assert_eq!(choices.base[0].printers[0].printer, "Acme M 0.4 nozzle");
    assert_eq!(
        choices
            .by_printer
            .iter()
            .map(|entry| (entry.printer.as_str(), entry.presets.clone()))
            .collect::<Vec<_>>(),
        [
            (
                "Acme M 0.4 nozzle",
                vec![
                    "Acme PLA Pro @Acme M 0.4 nozzle".to_owned(),
                    "Child PLA @Acme M 0.4 nozzle".to_owned()
                ]
            ),
            (
                "Acme M 0.6 nozzle",
                vec!["Basic PLA @Acme M 0.6 nozzle".to_owned()]
            )
        ]
    );
}

#[test]
fn filament_clone_returns_failures_first_and_rewrites_with_filament_id() {
    let input = catalog();
    let request = CloneFilamentPresetsRequest {
        sources: vec![FilamentCloneSource {
            preset: "Acme PLA Pro @Acme M 0.4 nozzle".into(),
            compatible_printer: "Acme M 0.4 nozzle".into(),
        }],
        name: "Acme PLA Pro".into(),
        filament_id: "P1234567".into(),
        vendor: "Acme".into(),
        filament_type: "PLA".into(),
        force_rewritten: false,
    };
    let result = clone_presets_for_filament(&input, &request).unwrap();
    assert!(result.presets.is_empty());
    assert_eq!(result.failures, ["Acme PLA Pro @Acme M 0.4 nozzle"]);
    let result = clone_presets_for_filament(
        &input,
        &CloneFilamentPresetsRequest {
            force_rewritten: true,
            ..request
        },
    )
    .unwrap();
    assert_eq!(result.presets.len(), 1);
    let doc = &result.presets[0].document;
    assert_eq!(result.presets[0].name, "Acme PLA Pro @Acme M 0.4 nozzle");
    assert_eq!(doc["name"], "Acme PLA Pro @Acme M 0.4 nozzle");
    assert_eq!(doc["filament_id"], "P1234567");
    assert_eq!(doc["from"], "User");
    assert_eq!(doc["inherits"], "");
    assert_eq!(doc["compatible_printers"], json!(["Acme M 0.4 nozzle"]));
    let fresh = clone_presets_for_filament(
        &input,
        &CloneFilamentPresetsRequest {
            name: "New PLA".into(),
            sources: vec![FilamentCloneSource {
                preset: "Acme PLA Pro @Acme M 0.4 nozzle".into(),
                compatible_printer: "Acme M 0.4 nozzle".into(),
            }],
            filament_id: "P7654321".into(),
            vendor: "New".into(),
            filament_type: "ABS".into(),
            force_rewritten: false,
        },
    )
    .unwrap();
    assert_eq!(fresh.presets[0].name, "New PLA @Acme M 0.4 nozzle");
    assert_eq!(fresh.presets[0].document["filament_vendor"], json!(["New"]));
    assert_eq!(fresh.presets[0].document["filament_type"], json!(["ABS"]));
}
