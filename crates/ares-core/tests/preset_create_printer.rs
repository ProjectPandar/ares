use ares_core::{
    CreatePrinterPresetsRequest, PrinterCreateInput, create_printer_presets, filament_edit_groups,
    generate_process_presets_data, printer_create_plan,
};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "machine", "name": "Acme M 0.4 nozzle", "printer_settings_id": "Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "250x0", "250x250", "0x250"], "printable_height": "250", "bed_custom_model": "src/a.stl", "bed_custom_texture": "src/b.svg"},
        {"type": "machine", "name": "Acme M 0.6 nozzle", "printer_settings_id": "Acme M 0.6 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.6", "nozzle_diameter": ["0.6"], "printable_area": ["0x0", "250x0", "250x250", "0x250"], "printable_height": "250"},
        {"type": "machine", "name": "Acme One 0.4 nozzle", "printer_settings_id": "Acme One 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme One", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "150x0", "150x150", "0x150"], "printable_height": "120", "bed_custom_model": "0011/one.stl", "bed_custom_texture": "0011/one.svg", "machine_start_gcode": "ONE"},
        {"type": "machine", "name": "Creality Ender-3 0.4 nozzle", "printer_settings_id": "Creality Ender-3 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Creality Ender-3", "printer_variant": "0.4", "nozzle_diameter": ["0.4", "0.4"], "printable_area": ["0x0", "220x0", "220x220", "0x220"], "printable_height": "250", "bed_custom_model": "2222/ender.stl", "bed_custom_texture": "2222/ender.svg", "machine_start_gcode": "ENDER"},
        {"type": "filament", "name": "Acme PLA @Acme M 0.4 nozzle", "filament_settings_id": ["Acme PLA @Acme M 0.4 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_id": "GFAC01", "filament_vendor": ["Acme"], "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.4 nozzle"]},
        {"type": "process", "name": "0.20mm Standard @Acme M 0.4 nozzle", "print_settings_id": "0.20mm Standard @Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "layer_height": "0.2", "initial_layer_print_height": "0.2", "line_width": "0.4", "initial_layer_line_width": "0.4", "outer_wall_line_width": "0.4", "inner_wall_line_width": "0.4", "top_surface_line_width": "0.4", "sparse_infill_line_width": "0.4", "internal_solid_infill_line_width": "0.4", "support_line_width": "0.4", "wall_loops": "2", "top_shell_layers": "5", "bottom_shell_layers": "3", "compatible_printers": ["Acme M 0.4 nozzle"]}
    ]}]})
    .to_string()
}

#[test]
fn printer_plan_checks_names_nozzle_and_printable_area() {
    let input = PrinterCreateInput {
        create_nozzle: false,
        vendor: " New ".into(),
        model: " Printer ".into(),
        source_printer: "Acme M 0.4 nozzle".into(),
        nozzle: "0,6".into(),
        bed_x: "220".into(),
        bed_y: "250".into(),
        origin_x: "10".into(),
        origin_y: "15".into(),
        max_height: "200".into(),
        bed_custom_model: String::new(),
        bed_custom_texture: String::new(),
    };
    let plan = printer_create_plan(&catalog(), &input).unwrap();
    assert_eq!(plan.model_name, "New Printer");
    assert_eq!(plan.nozzle, "0.6");
    assert_eq!(plan.printer_name, "New Printer 0.6 nozzle");
    assert_eq!(
        plan.printable_area.unwrap(),
        ["-10x-15", "210x-15", "210x235", "-10x235"]
    );
    assert_eq!(plan.printable_height, Some(200.0));
    let nozzle = printer_create_plan(
        &catalog(),
        &PrinterCreateInput {
            create_nozzle: true,
            vendor: "".into(),
            model: "".into(),
            nozzle: "0.6".into(),
            ..input
        },
    )
    .unwrap();
    assert_eq!(nozzle.model_name, "Acme M");
    assert_eq!(nozzle.printer_name, "Acme M 0.6 nozzle");
    assert!(nozzle.printable_area.is_none());
    let bad = printer_create_plan(
        &catalog(),
        &PrinterCreateInput {
            vendor: "".into(),
            ..nozzle_input()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(bad.contains("You have not selected the vendor and model"));
    let bad = printer_create_plan(
        &catalog(),
        &PrinterCreateInput {
            nozzle: "0".into(),
            ..nozzle_input()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(bad.contains("The entered nozzle diameter is invalid"));
    let bad = printer_create_plan(
        &catalog(),
        &PrinterCreateInput {
            origin_x: "220".into(),
            ..nozzle_input()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(bad.contains("Please check bed printable shape and origin input"));
}

fn nozzle_input() -> PrinterCreateInput {
    PrinterCreateInput {
        create_nozzle: false,
        vendor: "New".into(),
        model: "Printer".into(),
        source_printer: "Acme M 0.4 nozzle".into(),
        nozzle: "0.6".into(),
        bed_x: "220".into(),
        bed_y: "220".into(),
        origin_x: "0".into(),
        origin_y: "0".into(),
        max_height: "200".into(),
        bed_custom_model: String::new(),
        bed_custom_texture: String::new(),
    }
}

#[test]
fn process_generation_matches_the_upstream_formulas() {
    let small = generate_process_presets_data(0.2);
    assert_eq!(small[0], ("layer_height", "0.1".to_owned()));
    assert_eq!(small[2], ("line_width", "0.2".to_owned()));
    assert_eq!(small[10], ("wall_loops", "4".to_owned()));
    assert_eq!(small[11], ("top_shell_layers", "10".to_owned()));
    assert_eq!(small[12], ("bottom_shell_layers", "6".to_owned()));
    let normal = generate_process_presets_data(0.4);
    assert_eq!(normal[10].1, "2");
    assert_eq!(normal[11].1, "5");
    assert_eq!(normal[12].1, "3");
}

#[test]
fn printer_creation_clones_filament_process_and_printer_with_conflicts() {
    let input = nozzle_input();
    let request = CreatePrinterPresetsRequest {
        input: input.clone(),
        base_printer: "Acme M 0.4 nozzle".into(),
        filament_sources: vec!["Acme PLA @Acme M 0.4 nozzle".into()],
        process_sources: vec!["0.20mm Standard @Acme M 0.4 nozzle".into()],
        process_template: true,
        force_rewritten: false,
        force_filament: false,
        force_process: false,
        timestamp: "2026_12_30_05_00_00".into(),
    };
    let result = create_printer_presets(&catalog(), &request).unwrap();
    assert!(
        result.filament_failures.is_empty()
            && result.process_failures.is_empty()
            && result.printer_failures.is_empty()
    );
    assert_eq!(
        result
            .presets
            .iter()
            .map(|p| (p.kind, p.name.as_str()))
            .collect::<Vec<_>>(),
        [
            ("filament", "Acme PLA @New Printer 0.6 nozzle"),
            ("process", "0.20mm Standard @New Printer 0.6 nozzle"),
            ("machine", "New Printer 0.6 nozzle"),
        ]
    );
    let filament = &result.presets[0].document;
    assert_eq!(
        filament["filament_settings_id"],
        json!(["Acme PLA @New Printer 0.6 nozzle"])
    );
    assert_eq!(
        filament["compatible_printers"],
        json!(["New Printer 0.6 nozzle"])
    );
    assert_eq!(filament["filament_id"], "GFAC01");
    let process = &result.presets[1].document;
    assert_eq!(process["layer_height"], "0.3");
    assert_eq!(process["line_width"], "0.6");
    assert_eq!(
        process["compatible_printers"],
        json!(["New Printer 0.6 nozzle"])
    );
    let machine = &result.presets[2].document;
    assert_eq!(machine["printer_model"], "New Printer");
    assert_eq!(machine["printer_variant"], "0.6");
    assert_eq!(machine["nozzle_diameter"], json!(["0.6"]));
    assert_eq!(
        machine["printable_area"],
        json!(["0x0", "220x0", "220x220", "0x220"])
    );
    assert_eq!(machine["printable_height"], "200");
    assert_eq!(machine["printer_settings_id"], "New Printer 0.6 nozzle");
    let conflict = create_printer_presets(&catalog(), &request).unwrap();
    assert_eq!(conflict.presets.len(), 3);
    let existing = format!(
        "{{\"vendors\":[],\"imports\":[{{\"profiles\":{}}}]}}",
        serde_json::to_string(&json!([
            {"type":"machine","name":"Acme M 0.4 nozzle","printer_settings_id":"Acme M 0.4 nozzle","version":"2.5.5.0","from":"User","inherits":"","printer_model":"Acme M","printer_variant":"0.4","nozzle_diameter":["0.4"]},
            {"type":"filament","name":"Acme PLA @Acme M 0.4 nozzle","filament_settings_id":["Acme PLA @Acme M 0.4 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC01","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Acme M 0.4 nozzle"]},
            {"type":"process","name":"0.20mm Standard @Acme M 0.4 nozzle","print_settings_id":"0.20mm Standard @Acme M 0.4 nozzle","version":"2.5.5.0","from":"User","inherits":"","layer_height":"0.2"},
            {"type":"filament","name":"Acme PLA @New Printer 0.6 nozzle","filament_settings_id":["Acme PLA @New Printer 0.6 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC01","filament_type":["PLA"]},
            {"type":"process","name":"0.20mm Standard @New Printer 0.6 nozzle","print_settings_id":"0.20mm Standard @New Printer 0.6 nozzle","version":"2.5.5.0","from":"User","inherits":"","layer_height":"0.2"},
            {"type":"machine","name":"New Printer 0.6 nozzle","printer_settings_id":"New Printer 0.6 nozzle","version":"2.5.5.0","from":"User","inherits":"","printer_model":"New Printer","printer_variant":"0.6","nozzle_diameter":["0.6"]}
        ])).unwrap()
    );
    let failed = create_printer_presets(&existing, &request).unwrap();
    assert!(failed.presets.is_empty());
    assert_eq!(failed.filament_failures.len(), 1);
    assert_eq!(failed.process_failures.len(), 1);
    assert_eq!(failed.printer_failures.len(), 1);
    assert!(failed.presets.is_empty());
    let forced = create_printer_presets(
        &existing,
        &CreatePrinterPresetsRequest {
            force_rewritten: true,
            force_filament: false,
            force_process: false,
            ..request
        },
    )
    .unwrap();
    assert_eq!(forced.presets.len(), 3);
}

#[test]
fn edit_groups_collect_same_filament_id_presets_by_printer() {
    let info = filament_edit_groups(&catalog(), "GFAC01").unwrap();
    assert_eq!(info.vendor, "Acme");
    assert_eq!(info.filament_type, "PLA");
    assert_eq!(info.serial, "");
    assert_eq!(info.presets, ["Acme PLA @Acme M 0.4 nozzle"]);
    assert_eq!(info.groups.len(), 1);
    assert_eq!(info.groups[0].printer, "Acme M 0.4 nozzle");
}

#[test]
fn printer_plan_reports_each_upstream_refusal() {
    let c = catalog();
    // CreatePresetsDialog.cpp:3423 nozzle mode needs a selected base printer.
    let message = printer_create_plan(
        &c,
        &PrinterCreateInput {
            create_nozzle: true,
            source_printer: String::new(),
            ..nozzle_input()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(message.contains(
        "You have not yet selected the printer to replace the nozzle for; please choose a printer."
    ));
    // CreatePresetsDialog.cpp:3392, 3416, 3443 are exercised in printer_plan_checks_names_nozzle_and_printable_area.
    let system = json!({"vendors": [{
        "id": "Sys",
        "index": {"name": "Sys", "version": "1", "machine_model_list": [
            {"name": "New Printer", "sub_path": "machine/Model.json"}
        ], "process_list": [], "filament_list": [], "machine_list": [
            {"name": "New Printer 0.6 nozzle", "sub_path": "machine/M.json"}
        ]},
        "files": {"machine/Model.json": {
            "type": "machine_model", "name": "New Printer", "nozzle_diameter": "0.6", "model_id": "NP1"
        }, "machine/M.json": {
            "type": "machine", "name": "New Printer 0.6 nozzle", "printer_settings_id": "New Printer 0.6 nozzle",
            "version": "2.5.5.0", "from": "system", "inherits": "", "printer_model": "New Printer",
            "printer_variant": "0.6", "nozzle_diameter": ["0.6"], "instantiation": "true"
        }}
    }], "imports": [{"profiles": [
        {"type": "machine", "name": "Acme M 0.4 nozzle", "printer_settings_id": "Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]}
    ]}]}).to_string();
    // CreatePresetsDialog.cpp:3460 existing system printer refuses creation with available nozzles.
    let message = printer_create_plan(&system, &nozzle_input())
        .unwrap()
        .system_preset
        .unwrap()
        .message;
    assert!(
        message.starts_with("The system preset does not allow creation."),
        "{message}"
    );
    assert!(message.contains("Available nozzle profiles for this printer:"));
    assert!(message.contains("0.6  "));
    assert!(message.ends_with("Choose YES to switch existing preset:\nNew Printer 0.6 nozzle"));
}

#[test]
fn page2_printer_choices_follow_sort_with_nozzle_diameter() {
    let machines = [
        ("Acme M 0.4 nozzle", "Acme M", "0.4", json!(["0.4"])),
        ("Acme M 0.6 nozzle", "Acme M", "0.6", json!(["0.6"])),
        ("Acme N 0.4 nozzle", "Acme N", "0.4", json!(["0.4", "0.4"])),
        ("Acme N 0.6 nozzle", "Acme N", "0.6", json!(["0.6", "0.6"])),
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
    let models = [("Acme M", "AM1"), ("Acme N", "AN1")];
    let mut model_list = Vec::new();
    for (model, id) in models {
        let path = format!("machine/{model}.json");
        model_list.push(json!({"name": model, "sub_path": path}));
        files.insert(path, json!({"type": "machine_model", "name": model, "nozzle_diameter": "0.4;0.6", "model_id": id}));
    }
    let catalog = json!({"vendors": [{
        "id": "Sys", "index": {"name": "Sys", "version": "1", "machine_model_list": model_list, "process_list": [], "filament_list": [], "machine_list": list},
        "files": files
    }], "imports": []}).to_string();
    // CreatePresetsDialog.cpp:3168-3240: selected nozzle 0.6 orders 0.6 before 0.4,
    // models with another nozzle count are left out, and the label is "model @ variant nozzle".
    let high =
        ares_core::printer_page2_choices(&catalog, Some("Sys"), Some("Acme M 0.4 nozzle"), 0.6)
            .unwrap();
    assert_eq!(high.vendors, ["Sys"]);
    assert_eq!(
        high.models
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>(),
        ["Acme M @ 0.6 nozzle", "Acme M @ 0.4 nozzle"]
    );
    assert_eq!(high.models[0].preset, "Acme M 0.6 nozzle");
    let low =
        ares_core::printer_page2_choices(&catalog, Some("Sys"), Some("Acme M 0.4 nozzle"), 0.4)
            .unwrap();
    assert_eq!(
        low.models
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>(),
        ["Acme M @ 0.4 nozzle", "Acme M @ 0.6 nozzle"]
    );
}

#[test]
fn page2_presets_and_messages_match_upstream() {
    // CreatePresetsDialog.cpp:2580-2600: both lists stay empty until a model is chosen.
    let empty = ares_core::printer_page2_presets(&catalog(), None, true).unwrap();
    assert!(empty.filaments.is_empty() && empty.processes.is_empty());
    // CreatePresetsDialog.cpp:2835-2990 messages.
    assert_eq!(
        ares_core::printer_create_missing_filament_message(),
        "You need to select at least one filament preset."
    );
    assert_eq!(
        ares_core::printer_create_missing_process_message(),
        "You need to select at least one process preset."
    );
    assert!(ares_core::printer_create_name_exists(&catalog(), "Acme M 0.4 nozzle").unwrap());
    assert!(!ares_core::printer_create_name_exists(&catalog(), "Missing Printer").unwrap());
    assert_eq!(
        ares_core::printer_create_filament_failed_message(&["A @P".to_owned(), "B @P".to_owned()]),
        "Create filament presets failed. As follows:\n\tA @P\n\tB @P\n\nDo you want to rewrite it?"
    );
    assert_eq!(
        ares_core::printer_create_process_failed_message(&["C @P".to_owned()]),
        "Create process presets failed. As follows:\n\tC @P\n\nDo you want to rewrite it?"
    );
    assert_eq!(
        ares_core::PRINTER_NAME_EXISTS_MESSAGE,
        "The printer preset you created already has a preset with the same name. Do you want to overwrite it?\n\tYes: Overwrite the printer preset with the same name, and filament and process presets with the same preset name will be recreated and filament and process presets without the same preset name will be reserved.\n\tCancel: Do not create a preset; return to the creation interface."
    );
    let with_template = json!({"vendors": [{
        "id": "Template",
        "index": {"name": "Template", "version": "1", "machine_model_list": [], "machine_list": [], "process_list": [
            {"name": "process template", "sub_path": "process/p.json"}
        ], "filament_list": [
            {"name": "Generic PLA template", "sub_path": "filament/f.json"}
        ]},
        "files": {
            "process/p.json": {"type": "process", "name": "process template", "instantiation": "false", "version": "2.5.5.0", "from": "system", "inherits": ""},
            "filament/f.json": {"type": "filament", "name": "Generic PLA template", "instantiation": "false", "version": "2.5.5.0", "from": "system", "inherits": ""}
        }
    }], "imports": [{"profiles": [
        {"type": "machine", "name": "Acme M 0.4 nozzle", "printer_settings_id": "Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_model": "Acme M", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]},
        {"type": "filament", "name": "Own PLA @Acme M 0.4 nozzle", "filament_settings_id": ["Own PLA @Acme M 0.4 nozzle"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_id": "GF1", "filament_vendor": ["Acme"], "filament_type": ["PLA"], "compatible_printers": ["Acme M 0.4 nozzle"]},
        {"type": "process", "name": "0.20mm @Acme M 0.4 nozzle", "print_settings_id": "0.20mm @Acme M 0.4 nozzle", "version": "2.5.5.0", "from": "User", "inherits": "", "compatible_printers": ["Acme M 0.4 nozzle"]}
    ]}]}).to_string();
    let template =
        ares_core::printer_page2_presets(&with_template, Some("Acme M 0.4 nozzle"), true).unwrap();
    assert_eq!(template.filaments, ["Generic PLA template"]);
    assert_eq!(template.processes, ["process template"]);
    let current =
        ares_core::printer_page2_presets(&with_template, Some("Acme M 0.4 nozzle"), false).unwrap();
    assert_eq!(current.filaments, ["Own PLA @Acme M 0.4 nozzle"]);
    assert_eq!(current.processes, ["0.20mm @Acme M 0.4 nozzle"]);
}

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
