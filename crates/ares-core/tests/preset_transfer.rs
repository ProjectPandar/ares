use ares_core::{ConfigOverrides, PresetRef, TransferTarget};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "P1", "print_settings_id": "P1", "version": "2.5.5.0", "from": "User", "inherits": "", "layer_height": "0.2", "wall_loops": "2", "printer_model": "X"},
        {"type": "process", "name": "P2", "print_settings_id": "P2", "version": "2.5.5.0", "from": "User", "inherits": "", "layer_height": "0.25", "wall_loops": "3"},
        {"type": "filament", "name": "F PLA", "filament_settings_id": ["F PLA"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_type": ["PLA"], "filament_density": ["1.24"]},
        {"type": "filament", "name": "F PETG", "filament_settings_id": ["F PETG"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_type": ["PETG"], "filament_density": ["1.27"]},
        {"type": "machine", "name": "M1", "printer_settings_id": "M1", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_extruder_variant": ["Direct Drive Standard"], "nozzle_diameter": ["0.4", "0.4"]},
        {"type": "machine", "name": "M2", "printer_settings_id": "M2", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive Standard"], "nozzle_diameter": ["0.4", "0.4"]},
        {"type": "machine", "name": "M4", "printer_settings_id": "M4", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_extruder_variant": ["Direct Drive High Flow"], "nozzle_diameter": ["0.4", "0.4"]}
    ]}]})
    .to_string()
}

#[test]
fn dirty_rows_have_old_new_values_and_hide_searchless_keys() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let rows = ares_core::preset_change_rows(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
    )
    .unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.key.as_str(),
                row.old_value.as_str(),
                row.new_value.as_str()
            ))
            .collect::<Vec<_>>(),
        [("layer_height", "0.2", "0.3"), ("wall_loops", "2", "4")]
    );
}

#[test]
fn transfer_keeps_only_ticked_options_on_the_target() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let selected = vec!["layer_height".to_owned()];
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        TransferTarget {
            name: "P2",
            selected: Some(&selected),
            old_printer: None,
            new_printer: None,
        },
    )
    .unwrap();
    assert!(result.transferable);
    let target = serde_json::to_value(&result.config).unwrap();
    assert_eq!(target["layer_height"], "0.3");
    assert_eq!(target["wall_loops"], "3");
}

#[test]
fn save_puts_unticked_options_back_to_the_old_value() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let selected = vec!["layer_height".to_owned()];
    let config = ares_core::preset_saved_config(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        &selected,
    )
    .unwrap();
    let saved = serde_json::to_value(&config).unwrap();
    assert_eq!(saved["layer_height"], "0.3");
    assert_eq!(saved["wall_loops"], "2");
}

#[test]
fn filament_type_change_disables_transfer_and_printer_presets_never_transfer() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"filament_type":["ABS"]}"#).unwrap();
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "filament",
            name: "F PLA",
        },
        &edits,
        TransferTarget {
            name: "F PETG",
            selected: None,
            old_printer: None,
            new_printer: None,
        },
    )
    .unwrap();
    assert!(!result.transferable);
    let edits = ConfigOverrides::from_json(br#"{"nozzle_diameter":["0.4","0.4"]}"#).unwrap();
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "machine",
            name: "M1",
        },
        &edits,
        TransferTarget {
            name: "M2",
            selected: None,
            old_printer: None,
            new_printer: None,
        },
    )
    .unwrap();
    assert!(!result.transferable);
}

#[test]
fn an_empty_selection_transfers_nothing() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let selected: Vec<String> = Vec::new();
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        TransferTarget {
            name: "P2",
            selected: Some(&selected),
            old_printer: None,
            new_printer: None,
        },
    )
    .unwrap();
    let target = serde_json::to_value(&result.config).unwrap();
    assert_eq!(target["layer_height"], "0.25");
    assert_eq!(target["wall_loops"], "3");
}

#[test]
fn project_and_remembered_choices_follow_the_source_masks() {
    use ares_core::{UnsavedAction, UnsavedLeave};
    let fresh = ares_core::project_preset_prompt(UnsavedLeave::NewProject, false).unwrap();
    assert_eq!(fresh.title, "Creating a new project");
    assert_eq!(
        fresh.header,
        "You have previously modified your settings.\nYou can discard the preset values you have modified, or choose to transfer the modified values to the new project"
    );
    assert_eq!(
        fresh.actions,
        [
            UnsavedAction::Transfer,
            UnsavedAction::Discard,
            UnsavedAction::Save
        ]
    );
    assert!(fresh.remember);
    let saved = ares_core::project_preset_prompt(UnsavedLeave::NewProject, true).unwrap();
    assert_eq!(
        saved.header,
        "You have previously modified your settings.\nYou can save or discard the preset values you have modified."
    );
    assert_eq!(
        saved.actions,
        [UnsavedAction::Transfer, UnsavedAction::Discard]
    );
    assert!(ares_core::project_preset_prompt(UnsavedLeave::OpenProject, true).is_none());
    let open = ares_core::project_preset_prompt(UnsavedLeave::OpenProject, false).unwrap();
    assert_eq!(open.actions, [UnsavedAction::Discard, UnsavedAction::Save]);
    assert!(ares_core::project_preset_prompt(UnsavedLeave::Close, true).is_none());
    assert_eq!(
        ares_core::remembered_preset_action(
            Some(1),
            &[UnsavedAction::Discard, UnsavedAction::Save]
        ),
        None
    );
    assert_eq!(
        ares_core::remembered_preset_action(
            Some(2),
            &[UnsavedAction::Discard, UnsavedAction::Save]
        ),
        Some(UnsavedAction::Discard)
    );
    assert_eq!(
        ares_core::remembered_preset_action(
            Some(2),
            &[UnsavedAction::Transfer, UnsavedAction::Discard]
        ),
        None
    );
    assert_eq!(
        ares_core::remembered_preset_action(
            Some(3),
            &[UnsavedAction::Transfer, UnsavedAction::Discard]
        ),
        None
    );
    assert!(
        ares_core::unsaved_header("P", true)
            .ends_with("or choose to transfer the values you have modified to the new preset.")
    );
    assert_eq!(
        ares_core::unsaved_header("", false),
        "You have previously modified your settings.\nYou can save or discard the preset values you have modified."
    );
    assert_eq!(
        ares_core::transfer_missing(ares_core::ProfileKind::Filament, true, false, false),
        Some("type_changed")
    );
    assert_eq!(
        ares_core::transfer_missing(ares_core::ProfileKind::Machine, true, true, true),
        Some("no_transfer")
    );
    assert_eq!(
        ares_core::transfer_missing(ares_core::ProfileKind::Process, false, true, false),
        Some("no_target")
    );
    assert_eq!(
        ares_core::transfer_missing(ares_core::ProfileKind::Process, true, true, false),
        None
    );
    let info = |system, default, from_bundle| ares_core::PresetInfo {
        system,
        project_embedded: false,
        default,
        inherits: String::new(),
        alias: String::new(),
        from_bundle,
    };
    assert!(!ares_core::save_needs_name_dialog(&info(
        false, false, false
    )));
    assert!(ares_core::save_needs_name_dialog(&info(true, false, false)));
    assert!(ares_core::save_needs_name_dialog(&info(false, false, true)));
    assert!(ares_core::save_needs_name_dialog(&info(false, true, false)));
}

#[test]
fn printer_switch_compares_variant_lists_and_drops_entrywise_vector_rows() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["120","130"]}"#).unwrap();
    let selected = vec!["outer_wall_speed#1".to_owned()];
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        TransferTarget {
            name: "P2",
            selected: Some(&selected),
            old_printer: Some("M1"),
            new_printer: Some("M4"),
        },
    )
    .unwrap();
    assert!(result.transferable);
    assert!(result.no_transfer_variant);
    assert_eq!(result.dropped_variant_options, ["outer_wall_speed#1"]);
    let target = serde_json::to_value(&result.config).unwrap();
    assert_eq!(target["outer_wall_speed"], json!(["100"]));
}

#[test]
fn keep_in_new_project_takes_only_whole_rows_and_extruders_count() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"nozzle_diameter":["0.4","0.4","0.4"]}"#).unwrap();
    let config = ares_core::preset_keep_config(
        &input,
        PresetRef {
            kind: "machine",
            name: "M1",
        },
        &edits,
        None,
    )
    .unwrap();
    let value = serde_json::to_value(&config).unwrap();
    assert_eq!(value["nozzle_diameter"], json!(["0.4", "0.4", "0.4"]));
}
