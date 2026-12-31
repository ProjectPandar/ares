use ares_core::{
    ConfigOverrides, PresetSaveOptions, process_config, process_dirty_options, process_save_as,
};
use serde_json::{Value, json};

fn catalog() -> Value {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.0.0", "layer_height": "0.2"},
        {"type": "process", "name": "Derived", "print_settings_id": "Derived", "version": "2.5.0.0", "inherits": "Root", "wall_loops": "3"},
        {"type": "process", "name": "Unavailable", "print_settings_id": "Unavailable", "version": "2.5.0.0", "inherits": "Not installed"}
    ]}]})
}

#[test]
fn derived_process_save_preserves_existing_differences_and_the_resolved_parent() {
    let mut catalog = catalog();
    let input = catalog.to_string();
    let original = serde_json::to_value(process_config(&input, "Derived").unwrap()).unwrap();
    assert_eq!(original["layer_height"], "0.2");
    let equivalent = ConfigOverrides::from_json(br#"{"layer_height": "0.2000"}"#).unwrap();
    assert!(
        process_dirty_options(&input, "Derived", &equivalent)
            .unwrap()
            .is_empty()
    );

    let edits = ConfigOverrides::from_json(br#"{"layer_height": "0.3"}"#).unwrap();
    let bytes = process_save_as(&input, "Derived", "Copy", &edits).unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["inherits"], "Root");
    assert_eq!(saved["print_settings_id"], "Copy");
    assert_eq!(saved["from"], "User");
    assert_eq!(saved["wall_loops"], "3");
    for key in ["print_extruder_id", "print_extruder_variant"] {
        assert_eq!(saved[key], original[key]);
    }
    catalog["imports"][0]["profiles"]
        .as_array_mut()
        .unwrap()
        .push(saved);
    let reread =
        serde_json::to_value(process_config(&catalog.to_string(), "Copy").unwrap()).unwrap();
    assert_eq!(reread["wall_loops"], "3");
    assert_eq!(reread["layer_height"], "0.3");
}

#[test]
fn save_as_rejects_invalid_and_unavailable_names_and_non_process_edits() {
    let input = catalog().to_string();
    for name in [
        "",
        " Root",
        "Root ",
        "Root",
        "Unavailable",
        "COM1.json",
        "bad\nname",
        "Copy (modified)",
        "a/b",
        &"a".repeat(151),
        &"é".repeat(116),
    ] {
        assert!(
            process_save_as(&input, "Root", name, &ConfigOverrides::default()).is_err(),
            "{name:?}"
        );
    }
    let printer_edit = ConfigOverrides::from_json(br#"{"machine_start_gcode":"G28"}"#).unwrap();
    assert!(process_save_as(&input, "Root", "Copy", &printer_edit).is_err());
}

#[test]
fn generic_editor_handles_printer_and_filament_presets() {
    let input = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "machine", "name": "Printer", "printer_settings_id": "Printer", "version": "2.5.0.0", "nozzle_diameter": ["0.4"], "machine_start_gcode": "G28"},
        {"type": "filament", "name": "Filament", "filament_settings_id": "Filament", "version": "2.5.0.0", "filament_type": ["PLA"], "nozzle_temperature": ["200"]}
    ]}]})
    .to_string();
    assert!(ares_core::preset_name_taken(&input, "machine", "Printer").unwrap());
    assert!(!ares_core::preset_name_taken(&input, "filament", "Printer").unwrap());
    let printer =
        serde_json::to_value(ares_core::preset_config(&input, "machine", "Printer").unwrap())
            .unwrap();
    assert_eq!(printer["machine_start_gcode"], "G28");
    let filament =
        serde_json::to_value(ares_core::preset_config(&input, "filament", "Filament").unwrap())
            .unwrap();
    assert_eq!(filament["nozzle_temperature"][0], "200");
    let edits = ConfigOverrides::from_json(br#"{"machine_start_gcode":"G29"}"#).unwrap();
    assert_eq!(
        ares_core::preset_dirty_options(&input, "machine", "Printer", &edits).unwrap(),
        ["machine_start_gcode"]
    );
    let bytes =
        ares_core::preset_save_as(&input, "machine", "Printer", "Printer Copy", &edits).unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(saved.get("type").is_none());
    assert_eq!(saved["printer_settings_id"], "Printer Copy");
    assert_eq!(saved["machine_start_gcode"], "G29");
    let filament_edits = ConfigOverrides::from_json(br#"{"filament_type":["PETG"]}"#).unwrap();
    let bytes = ares_core::preset_save_as(
        &input,
        "filament",
        "Filament",
        "Filament Copy",
        &filament_edits,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(saved.get("type").is_none());
    assert_eq!(saved["filament_settings_id"], json!(["Filament Copy"]));
    assert_eq!(saved["filament_type"][0], "PETG");
}

fn lifecycle_catalog() -> Value {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.5.0", "from": "system", "outer_wall_speed": ["100"], "layer_height": "0.2"},
        {"type": "process", "name": "User Proc", "print_settings_id": "User Proc", "version": "2.5.5.0", "from": "User", "inherits": "Root", "wall_loops": "3"},
        {"type": "process", "name": "Vendor Process", "print_settings_id": "Vendor Process", "version": "2.5.5.0", "from": "system", "alias": "Vendor Alias", "layer_height": "0.3"},
        {"type": "machine", "name": "Sys Printer", "printer_settings_id": "Sys Printer", "version": "2.5.5.0", "from": "system", "nozzle_diameter": ["0.4", "0.4"], "printer_model": "Test", "printer_variant": "0.4"},
        {"type": "machine", "name": "User Printer", "printer_settings_id": "User Printer", "version": "2.5.5.0", "from": "User", "inherits": "Sys Printer", "nozzle_diameter": ["0.4", "0.4"]},
        {"type": "filament", "name": "Sys Filament", "filament_settings_id": ["Sys Filament"], "version": "2.5.5.0", "from": "system", "filament_id": "GF001", "filament_type": ["PLA"], "filament_flow_ratio": ["1"], "compatible_printers": []},
        {"type": "filament", "name": "User Filament", "filament_settings_id": ["User Filament"], "version": "2.5.5.0", "from": "User", "inherits": "Sys Filament", "nozzle_temperature": ["210"]}
    ]}]})
}

#[test]
fn deep_dirty_options_report_indexed_nullable_and_printer_count_entries() {
    let input = lifecycle_catalog().to_string();
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["100","200"]}"#).unwrap();
    assert_eq!(
        ares_core::preset_dirty_options_deep(&input, "process", "User Proc", &edits, true).unwrap(),
        ["outer_wall_speed#1"]
    );
    let nil = ConfigOverrides::from_json(br#"{"filament_flow_ratio":["nil"]}"#).unwrap();
    assert_eq!(
        ares_core::preset_dirty_options_deep(&input, "filament", "User Filament", &nil, true)
            .unwrap(),
        ["filament_flow_ratio#0"]
    );
    assert!(ConfigOverrides::from_json(br#"{"extruders_count":"1"}"#).is_err());
    assert_eq!(
        ares_core::preset_dirty_options_with_count(
            &input,
            ares_core::PresetRef {
                kind: "machine",
                name: "User Printer"
            },
            &ConfigOverrides::default(),
            Some(1),
            true,
        )
        .unwrap(),
        ["extruders_count"]
    );
    let nozzle = ConfigOverrides::from_json(br#"{"nozzle_diameter":["0.4"]}"#).unwrap();
    let dirty =
        ares_core::preset_dirty_options_deep(&input, "machine", "User Printer", &nozzle, true)
            .unwrap();
    assert_eq!(dirty, ["extruders_count"]);
}

#[test]
fn name_check_matches_save_preset_dialog_statuses_and_messages() {
    let input = lifecycle_catalog().to_string();
    let check = |name: &str, selected: Option<&str>| {
        ares_core::preset_check_name(&input, "process", name, selected, None).unwrap()
    };
    assert_eq!(
        check("Fresh", None).status,
        ares_core::PresetNameStatus::Valid
    );
    assert_eq!(
        check("bad/name", None).message,
        "Name is invalid;\nillegal characters: <>[]:/\\|?*\""
    );
    assert_eq!(
        check("Copy (modified)", None).message,
        "Name is invalid;\nillegal suffix:\n\t (modified)"
    );
    assert_eq!(
        check("Default Setting", None).message,
        "Name is unavailable."
    );
    let imported_root = check("Root", Some("User Proc"));
    assert_eq!(imported_root.status, ares_core::PresetNameStatus::Warning);
    assert_eq!(
        imported_root.message,
        "Preset \"Root\" already exists.\nPlease note that saving will overwrite the current preset."
    );
    let warning = check("User Proc", Some("Root"));
    assert_eq!(warning.status, ares_core::PresetNameStatus::Warning);
    assert!(warning.overwrite);
    assert_eq!(
        warning.message,
        "Preset \"User Proc\" already exists.\nPlease note that saving will overwrite the current preset."
    );
    assert_eq!(
        check("", None).message,
        "The name field is not allowed to be empty."
    );
    assert_eq!(
        check("bad\tname", None).message,
        "Name is invalid;\ncontrol characters are not allowed."
    );
    assert_eq!(
        check("CON.json", None).message,
        "The name is a reserved system name."
    );
    assert_eq!(
        check(" Start", None).message,
        "The name is not allowed to start with a space."
    );
    assert_eq!(
        check("End ", None).message,
        "The name is not allowed to end with a space."
    );
    assert_eq!(
        check("Vendor Alias", None).message,
        "The name cannot be the same as a preset alias name."
    );
    assert_eq!(
        check(&"a".repeat(151), None).message,
        "The name is too long."
    );
}

#[test]
fn save_as_supports_overwrite_detach_project_and_filament_prefill() {
    let input = lifecycle_catalog().to_string();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3"}"#).unwrap();
    assert!(ares_core::preset_save_as(&input, "process", "Root", "User Proc", &edits).is_err());
    let overwrite = ares_core::PresetSaveOptions {
        overwrite: true,
        ..Default::default()
    };
    let saved = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "process",
            name: "Root",
        },
        "User Proc",
        &edits,
        &overwrite,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["inherits"], "Root");
    assert_eq!(saved["print_settings_id"], "User Proc");
    assert_eq!(saved["layer_height"], "0.3");
    assert_eq!(saved["from"], "User");

    let detach = ares_core::PresetSaveOptions {
        detach: true,
        ..Default::default()
    };
    let saved = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "filament",
            name: "User Filament",
        },
        "Detached",
        &ConfigOverrides::default(),
        &detach,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["inherits"], "");
    assert_eq!(saved["filament_id"], "GF001");
    assert_eq!(saved["filament_settings_id"], json!(["Detached"]));

    let project = ares_core::PresetSaveOptions {
        save_to_project: true,
        ..Default::default()
    };
    let saved = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "filament",
            name: "Sys Filament",
        },
        "Project Filament",
        &ConfigOverrides::default(),
        &project,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["from"], "project");
    assert_eq!(saved["inherits"], "Sys Filament");

    let prefill = ares_core::PresetSaveOptions {
        active_printer: Some("Sys Printer".to_owned()),
        ..Default::default()
    };
    let saved = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "filament",
            name: "Sys Filament",
        },
        "Prefilled",
        &ConfigOverrides::default(),
        &prefill,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert!(saved.get("compatible_printers").is_none());
}

#[test]
fn catalog_replace_delete_and_child_before_parent_restore() {
    let child_first = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User", "inherits": "Parent", "wall_loops": "4"},
        {"type": "process", "name": "Parent", "print_settings_id": "Parent", "version": "2.5.5.0", "from": "User", "inherits": "Root", "layer_height": "0.25"},
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.5.0", "from": "system", "layer_height": "0.2"}
    ]}]})
    .to_string();
    let child =
        serde_json::to_value(ares_core::preset_config(&child_first, "process", "Child").unwrap())
            .unwrap();
    assert_eq!(child["layer_height"], "0.25");
    assert_eq!(child["wall_loops"], "4");

    let input = lifecycle_catalog().to_string();
    let mut handle = ares_core::PresetCatalogHandle::from_json(&input).unwrap();
    assert!(handle.preset_has_children(ares_core::ProfileKind::Process, "Root"));
    assert!(!ares_core::preset_can_delete(&input, "process", "Root").unwrap());
    assert!(ares_core::preset_can_delete(&input, "process", "User Proc").unwrap());
    assert!(
        !handle
            .delete_preset(ares_core::ProfileKind::Process, "Root")
            .unwrap()
    );
    assert!(
        handle
            .delete_preset(ares_core::ProfileKind::Process, "User Proc")
            .unwrap()
    );
    assert!(!handle.name_taken(ares_core::ProfileKind::Process, "User Proc"));
    let replacement = json!({"type": "process", "name": "Vendor Process", "print_settings_id": "Vendor Process", "version": "2.5.5.0", "from": "User", "inherits": "Root", "wall_loops": "5"}).to_string();
    handle
        .replace_import(replacement.as_bytes(), "process.json")
        .unwrap();
    let replacement = json!({"type": "process", "name": "User Proc", "print_settings_id": "User Proc", "version": "2.5.5.0", "from": "User", "inherits": "Root", "wall_loops": "6"}).to_string();
    handle
        .replace_import(replacement.as_bytes(), "process.json")
        .unwrap();
    assert!(handle.name_taken(ares_core::ProfileKind::Process, "User Proc"));
}

#[test]
fn system_filament_prefill_names_the_selected_printer_base() {
    let input = json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "A1", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}]
        },
        "files": {
            "model.json": {"name": "A1", "nozzle_diameter": "0.4"},
            "machine.json": {
                "type": "machine", "name": "Printer", "from": "system", "instantiation": "true",
                "printer_model": "A1", "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "P", "from": "system", "instantiation": "true",
                "layer_height": "0.2"
            },
            "filament.json": {
                "type": "filament", "name": "Sys Filament", "from": "system", "instantiation": "true",
                "filament_density": ["1.24"], "filament_type": ["PLA"], "compatible_printers": []
            }
        }
    }], "imports": []})
    .to_string();
    let options = PresetSaveOptions {
        active_printer: Some("Printer".to_owned()),
        ..Default::default()
    };
    let saved = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "filament",
            name: "Sys Filament",
        },
        "Copy Filament",
        &ConfigOverrides::default(),
        &options,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["compatible_printers"], json!(["Printer"]));
}

#[test]
fn a_filament_draft_may_carry_its_own_variant_column_list() {
    // Preset.cpp:4140-4183 add_correct_opts_to_diff walks the edited (opt_cur) entries:
    // filament_extruder_variant has one edited entry equal to the first saved column, so no
    // variant entry differs; nozzle_temperature#0 changes from 205 to 210, so the edited
    // length one yields exactly ["nozzle_temperature#0"].
    let input = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "filament", "name": "Two Columns", "filament_settings_id": ["Two Columns"],
         "version": "2.5.5.0", "from": "User",
         "filament_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"],
         "filament_type": ["PLA", "PLA"], "nozzle_temperature": ["205", "220"]}
    ]}]})
    .to_string();
    let edits = ConfigOverrides::from_json(
        br#"{"filament_extruder_variant":["Direct Drive Standard"],"nozzle_temperature":["210"]}"#,
    )
    .unwrap();
    assert_eq!(
        ares_core::preset_dirty_options(&input, "filament", "Two Columns", &edits).unwrap(),
        ["nozzle_temperature#0"]
    );
}

#[test]
fn an_inherits_draft_is_not_named_dirty() {
    let input = lifecycle_catalog().to_string();
    let without = ConfigOverrides::default();
    let with = ConfigOverrides::from_json(br#"{"inherits":""}"#).unwrap();
    let expected =
        ares_core::preset_dirty_options_deep(&input, "filament", "User Filament", &without, true)
            .unwrap();
    assert_eq!(
        ares_core::preset_dirty_options_deep(&input, "filament", "User Filament", &with, true)
            .unwrap(),
        expected
    );
    assert!(!expected.contains(&"inherits".to_owned()));
}
