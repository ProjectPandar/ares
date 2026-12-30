//! `PresetCollection::get_user_presets_for_printer` (`Preset.cpp:3452-3480`).

use ares_core::{PresetCatalogHandle, ProfileKind, UserPresetForPrinter};
use serde_json::{Value, json};

fn profile(kind: &str, name: &str, extra: Value) -> Value {
    let mut value = json!({
        "type": kind, "name": name, "version": "2.5.5.0", "from": "User",
        "inherits": ""
    });
    for (key, field) in extra.as_object().unwrap() {
        value[key] = field.clone();
    }
    value
}

fn catalog() -> String {
    let processes = json!([
        profile(
            "process",
            "Only Shop",
            json!({"compatible_printers": ["Shop Printer"]})
        ),
        profile(
            "process",
            "Two Printers",
            json!({"compatible_printers": ["Shop Printer", "Other Printer"]})
        ),
        profile("process", "No Printers", json!({})),
        profile(
            "process",
            "Chain Root",
            json!({"compatible_printers": ["Shop Printer"]})
        ),
        profile("process", "Chain Mid", json!({"inherits": "Chain Root"})),
        profile(
            "process",
            "Chain Child",
            json!({"inherits": "Chain Mid", "compatible_printers": ["Other Printer"]})
        ),
        profile(
            "process",
            "Project Shop",
            json!({"from": "project", "compatible_printers": ["Shop Printer"]})
        ),
        profile(
            "process",
            "Tree Root",
            json!({"compatible_printers": ["Shop Printer"]})
        ),
        profile("process", "Tree Child", json!({"inherits": "Tree Root"}))
    ]);
    let filaments = json!([profile(
        "filament",
        "Shop Filament",
        json!({"compatible_printers": ["Shop Printer"]})
    )]);
    json!({
        "vendors": [],
        "imports": [
            {"profiles": processes.as_array().unwrap().iter().cloned().chain(filaments.as_array().unwrap().iter().cloned()).collect::<Vec<_>>()},
            {"bundle": {}, "profiles": [profile("process", "Bundle Shop", json!({"compatible_printers": ["Shop Printer"]}))]}
        ]
    })
    .to_string()
}

fn entry(kind: ProfileKind, name: &str) -> UserPresetForPrinter {
    UserPresetForPrinter {
        kind,
        name: name.to_owned(),
    }
}

#[test]
fn user_presets_follow_compatible_list_chain_and_user_scope() {
    let handle = PresetCatalogHandle::from_json(&catalog()).unwrap();
    let shop = handle.user_presets_for_printer("Shop Printer").unwrap();
    assert_eq!(shop.len(), 4);
    assert!(shop.contains(&entry(ProfileKind::Process, "Only Shop")));
    assert!(shop.contains(&entry(ProfileKind::Filament, "Shop Filament")));
    let child = shop
        .iter()
        .position(|preset| preset.name == "Tree Child")
        .unwrap();
    let parent = shop
        .iter()
        .position(|preset| preset.name == "Tree Root")
        .unwrap();
    assert!(child < parent, "{shop:?}");
    let other = handle.user_presets_for_printer("Other Printer").unwrap();
    assert_eq!(other, vec![entry(ProfileKind::Process, "Chain Child")]);
}
