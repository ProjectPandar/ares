use ares_core::printer_page2_choices;
use serde_json::json;

use super::catalog;

#[test]
fn page2_sort_uses_f32_threshold_and_installed_nozzle_count() {
    let machines = [
        ("Acme M 0.2 nozzle", "Acme M", "0.2", json!(["0.2"])),
        ("Acme M 0.6 nozzle", "Acme M", "0.6", json!(["0.6"])),
        ("Zeta 0.4 nozzle", "Zeta", "0.4", json!(["0.4"])),
        ("Alpha 0.4 nozzle", "Alpha", "0.4", json!(["0.4"])),
        ("Dual 0.4 nozzle", "Dual", "0.4", json!(["0.4", "0.4"])),
    ];
    let mut files = serde_json::Map::new();
    let mut list = Vec::new();
    for (name, model, variant, nozzles) in machines {
        let path = format!("machine/{name}.json");
        list.push(json!({"name": name, "sub_path": path}));
        files.insert(
            path,
            json!({
                "type": "machine", "name": name, "printer_settings_id": name,
                "version": "2.5.5.0", "from": "system", "inherits": "",
                "printer_model": model, "printer_variant": variant, "nozzle_diameter": nozzles,
                "instantiation": "true"
            }),
        );
    }
    let mut model_list = Vec::new();
    for (model, id, nozzles) in [
        ("Acme M", "AM", "0.2;0.6"),
        ("Zeta", "Z", "0.4"),
        ("Alpha", "A", "0.4"),
        ("Dual", "D", "0.4"),
    ] {
        let path = format!("machine/{model}.json");
        model_list.push(json!({"name": model, "sub_path": path}));
        files.insert(path, json!({"type": "machine_model", "name": model, "nozzle_diameter": nozzles, "model_id": id}));
    }
    let catalog = json!({"vendors": [{
        "id": "Sys", "index": {"name": "Sys", "version": "1", "machine_model_list": model_list, "process_list": [], "filament_list": [], "machine_list": list},
        "files": files
    }], "imports": []}).to_string();
    let mut handle = ares_core::PresetCatalogHandle::from_json(&catalog).unwrap();
    let mut installed = std::collections::BTreeMap::new();
    let mut models = std::collections::BTreeMap::new();
    for (model, variants) in [
        ("Acme M", vec!["0.2", "0.6"]),
        ("Zeta", vec!["0.4"]),
        ("Alpha", vec!["0.4"]),
    ] {
        models.insert(
            model.to_owned(),
            variants.into_iter().map(str::to_owned).collect(),
        );
    }
    installed.insert("Sys".to_owned(), models);
    handle.set_installed_printers(installed);
    // :3168-3240 ties go right: Zeta is nearest, then right entries Alpha, Dual, then left Zeta.
    let f32_order = handle
        .printer_page2_choices(Some("Sys"), Some("Acme M 0.2 nozzle"), 0.4)
        .unwrap();
    assert_eq!(
        f32_order
            .models
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>(),
        [
            "Alpha @ 0.4 nozzle",
            "Dual @ 0.4 nozzle",
            "Zeta @ 0.4 nozzle",
            "Acme M @ 0.2 nozzle",
            "Acme M @ 0.6 nozzle"
        ]
    );
    // :3204 diff starts at 1: target 2.0 has no nearer entry, all entries ascend.
    let far = handle
        .printer_page2_choices(Some("Sys"), Some("Acme M 0.2 nozzle"), 2.0)
        .unwrap();
    assert_eq!(
        far.models
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>(),
        [
            "Acme M @ 0.2 nozzle",
            "Zeta @ 0.4 nozzle",
            "Alpha @ 0.4 nozzle",
            "Dual @ 0.4 nozzle",
            "Acme M @ 0.6 nozzle"
        ]
    );
}
