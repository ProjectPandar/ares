//! Review corrections for the generic preset editor: root overwrite of a child,
//! metadata whole-list options, exact vector element diffs, delete prompts and
//! filament temperature pair validation.

use ares_core::{ConfigOverrides, PresetSaveOptions};
use serde_json::{Value, json};

fn catalog() -> Value {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.5.0", "from": "User",
         "layer_height": "0.2", "outer_wall_speed": ["100", "200"], "post_process": ["a", "b"],
         "slicing_pipeline_plugin": ["p"], "inherits": ""},
        {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User",
         "inherits": "Root", "wall_loops": "3"},
        {"type": "filament", "name": "Hot", "filament_settings_id": ["Hot"], "version": "2.5.5.0", "from": "User",
         "filament_type": ["PLA"], "nozzle_temperature": ["200"], "nozzle_temperature_initial_layer": ["240"],
         "hot_plate_temp": ["60"], "hot_plate_temp_initial_layer": ["80"], "inherits": ""}
    ]}]})
}

#[test]
fn saving_a_child_under_its_parents_name_has_no_self_inherit() {
    let input = catalog().to_string();
    let options = PresetSaveOptions {
        overwrite: true,
        ..Default::default()
    };
    let bytes = ares_core::preset_save_as_with_options(
        &input,
        ares_core::PresetRef {
            kind: "process",
            name: "Child",
        },
        "Root",
        &ConfigOverrides::default(),
        &options,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["name"], "Root");
    assert!(
        saved
            .get("inherits")
            .is_none_or(|value| value.as_str() == Some(""))
    );
    assert_eq!(saved["wall_loops"], "3");
    let mut next = catalog();
    next["imports"][0]["profiles"][0] = saved;
    let reread = ares_core::preset_config(&next.to_string(), "process", "Root").unwrap();
    assert_eq!(serde_json::to_value(reread).unwrap()["wall_loops"], "3");
}

#[test]
fn serialized_and_plugin_picker_options_diff_as_a_whole_list() {
    let input = catalog().to_string();
    for (key, edit) in [
        ("post_process", r#"{"post_process":["c"]}"#),
        (
            "slicing_pipeline_plugin",
            r#"{"slicing_pipeline_plugin":["q"]}"#,
        ),
    ] {
        let overrides = ConfigOverrides::from_json(edit.as_bytes()).unwrap();
        assert_eq!(
            ares_core::preset_dirty_options(&input, "process", "Root", &overrides).unwrap(),
            [key]
        );
    }
}

#[test]
fn vector_elements_diff_exactly_while_scalar_float_is_approximate() {
    let input = catalog().to_string();
    let scalar = ConfigOverrides::from_json(br#"{"layer_height":"0.20005"}"#).unwrap();
    assert!(
        ares_core::preset_dirty_options(&input, "process", "Root", &scalar)
            .unwrap()
            .is_empty()
    );
    let grown = ConfigOverrides::from_json(br#"{"outer_wall_speed":["100.00005","210"]}"#).unwrap();
    assert_eq!(
        ares_core::preset_dirty_options(&input, "process", "Root", &grown).unwrap(),
        ["outer_wall_speed#0", "outer_wall_speed#1"]
    );
    let shrunk = ConfigOverrides::from_json(br#"{"outer_wall_speed":["100"]}"#).unwrap();
    assert!(
        ares_core::preset_dirty_options(&input, "process", "Root", &shrunk)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn delete_prompt_lists_inheritors_and_marks_filament_root() {
    let input = catalog().to_string();
    let refused = ares_core::preset_delete_prompt(&input, "process", "Root").unwrap();
    assert!(!refused.allowed);
    assert_eq!(
        refused.message,
        "Presets inherited by other presets cannot be deleted!\nThe following preset inherits this preset.\n - Child"
    );
    let filament = ares_core::preset_delete_prompt(&input, "filament", "Hot").unwrap();
    assert!(filament.allowed);
    assert_eq!(
        filament.message,
        "Are you sure to delete the selected preset?\nIf the preset corresponds to a filament currently in use on your printer, please reset the filament information for that slot."
    );
    let child = ares_core::preset_delete_prompt(&input, "process", "Child").unwrap();
    assert_eq!(
        child.message,
        "Are you sure you want to delete the selected preset?"
    );
}

#[test]
fn filament_temperature_pairs_warn_and_can_be_suppressed_for_the_session() {
    let input = catalog().to_string();
    let overrides =
        ConfigOverrides::from_json(br#"{"nozzle_temperature_initial_layer":["235"]}"#).unwrap();
    let warning = ares_core::preset_temperature_warning(&input, "Hot", &overrides)
        .unwrap()
        .unwrap();
    assert!(warning.starts_with(
        "Some first-layer and other-layer temperature pairs exceed safety limits.\n\nInvalid pairs:\n - Nozzle:"
    ));
    assert!(warning.contains(
        "\u{2022} first layer 235 \u{2103}, other layers 200 \u{2103}\n    \u{2022} max delta 30 \u{2103}, current delta 35 \u{2103}"
    ));
    assert!(warning.contains(
        " - Smooth High Temp Plate:\n    \u{2022} first layer 80 \u{2103}, other layers 60 \u{2103}"
    ));
    assert!(warning.ends_with("Continue anyway?"));
    ares_core::suppress_filament_temperature_warning("Hot");
    assert!(
        ares_core::preset_temperature_warning(&input, "Hot", &overrides)
            .unwrap()
            .is_none()
    );
}

#[test]
fn name_check_reports_incompatible_presets_and_ignores_incompatible_aliases() {
    let input = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.5.0", "from": "User", "inherits": ""},
        {"type": "process", "name": "Incompat", "print_settings_id": "Incompat", "version": "2.5.5.0", "from": "User", "inherits": "", "compatible": "false"},
        {"type": "process", "name": "Vendor Proc", "print_settings_id": "Vendor Proc", "version": "2.5.5.0", "from": "system", "inherits": "", "alias": "Hidden Alias", "compatible": "false"}
    ]}]})
    .to_string();
    let incompatible =
        ares_core::preset_check_name(&input, "process", "Incompat", Some("Root")).unwrap();
    assert_eq!(
        incompatible.message,
        "Preset \"Incompat\" already exists and is incompatible with the current printer.\nPlease note that saving will overwrite the current preset."
    );
    let selected =
        ares_core::preset_check_name(&input, "process", "Hidden Alias", Some("Vendor Proc"))
            .unwrap();
    assert_eq!(selected.status, ares_core::PresetNameStatus::Invalid);
    let unselected =
        ares_core::preset_check_name(&input, "process", "Hidden Alias", Some("Root")).unwrap();
    assert_eq!(unselected.status, ares_core::PresetNameStatus::Valid);
}

#[test]
fn overwrite_and_detach_preserve_parent_semantics() {
    let mut c = catalog();
    c["imports"][0]["profiles"].as_array_mut().unwrap().push(json!({
        "type": "process", "name": "Other", "print_settings_id": "Other", "version": "2.5.5.0", "from": "User",
        "inherits": "", "layer_height": "0.25"
    }));
    let input = c.to_string();
    let edits = ConfigOverrides::from_json(br#"{"wall_loops":"4"}"#).unwrap();
    let overwrite = PresetSaveOptions {
        overwrite: true,
        ..Default::default()
    };
    let saved: Value = serde_json::from_slice(
        &ares_core::preset_save_as_with_options(
            &input,
            ares_core::PresetRef {
                kind: "process",
                name: "Child",
            },
            "Child",
            &edits,
            &overwrite,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(saved["inherits"], "Root");
    assert_eq!(saved["wall_loops"], "4");
    let detach = PresetSaveOptions {
        overwrite: true,
        detach: true,
        ..Default::default()
    };
    let saved: Value = serde_json::from_slice(
        &ares_core::preset_save_as_with_options(
            &input,
            ares_core::PresetRef {
                kind: "process",
                name: "Child",
            },
            "Child",
            &edits,
            &detach,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(saved["inherits"], "");
    let replaced: Value = serde_json::from_slice(
        &ares_core::preset_save_as_with_options(
            &input,
            ares_core::PresetRef {
                kind: "process",
                name: "Child",
            },
            "Other",
            &edits,
            &overwrite,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(replaced["name"], "Other");
    assert_eq!(replaced["inherits"], "Root");
    assert_eq!(replaced["wall_loops"], "4");
    assert!(replaced.get("layer_height").is_none());
}
