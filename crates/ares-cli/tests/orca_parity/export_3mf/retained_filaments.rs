use std::{collections::BTreeMap, fs, path::Path};

use serde_json::{Value, json};

use super::super::{
    export_3mf_sliced::{invoke, write_saved_input},
    export_3mf_sliced_rejection::rewrite_project,
};
use super::archive_members;
use crate::OrcaRunner;

const SETTINGS: &str = "Metadata/project_settings.config";
const FILAMENT: &str = "AliZ PLA @P1-X1";
const UNRESOLVED: &str = "Unresolved fixture filament @P1-X1";
const FIELDS: [(&str, &str, &str); 8] = [
    ("compatible_process_expression_group", "", ""),
    ("pellet_flow_coefficient", "0.4157", "0.627"),
    ("filament_retract_after_wipe", "nil", "31%"),
    ("filament_retract_length_toolchange", "nil", "7"),
    ("filament_retract_lift_above", "nil", "1.2"),
    ("filament_retract_lift_below", "nil", "3.4"),
    ("filament_retract_lift_enforce", "nil", "Top Only"),
    ("filament_retract_restart_extra_toolchange", "nil", "0.2"),
];

enum Slot {
    Omitted,
    Authored,
    Unresolved,
}

#[test]
fn fills_omitted_settings_from_a_resolvable_retained_filament() {
    compare_export(Slot::Omitted);
}

#[test]
fn keeps_authored_settings_of_a_resolvable_retained_filament() {
    compare_export(Slot::Authored);
}

#[test]
fn leaves_omitted_settings_absent_for_an_unresolved_retained_filament() {
    compare_export(Slot::Unresolved);
}

fn compare_export(slot: Slot) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_saved_input(&runner, &source);
    let input = rewrite_project(
        &fs::read(source.join("saved.3mf")).unwrap(),
        |name, text| {
            if name != SETTINGS {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            assert_eq!(config["filament_settings_id"], json!([FILAMENT]));
            assert_eq!(config["inherits_group"], json!(["", "", ""]));
            assert_eq!(config["different_settings_to_system"], json!(["", "", ""]));
            let map = config.as_object_mut().unwrap();
            for (key, _, authored) in FIELDS {
                map.remove(key);
                if matches!(slot, Slot::Authored) {
                    map.insert(key.into(), json!([authored]));
                }
            }
            if matches!(slot, Slot::Unresolved) {
                config["filament_settings_id"] = json!([UNRESOLVED]);
                config["inherits_group"][1] = json!(UNRESOLVED);
            }
            serde_json::to_string(&config).unwrap()
        },
    );
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("saved.3mf"), &input).unwrap();
    }
    let input_members = archive_members(&native.join("saved.3mf"));
    let (_, settings) = input_members
        .iter()
        .find(|(name, _)| name == SETTINGS)
        .unwrap();
    assert_slot(settings, &slot, false);

    let args = ["--export-3mf", "export.3mf", "saved.3mf"];
    assert_eq!(
        invoke(runner.bin(), &native, &args),
        Some(0),
        "{}",
        native.display()
    );
    let expected = unsliced_members(&native);
    assert_slot(&expected[SETTINGS], &slot, true);
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args),
        Some(0),
        "{}",
        ares.display()
    );
    let actual = unsliced_members(&ares);
    assert!(
        actual[SETTINGS] == expected[SETTINGS],
        "whole raw settings differ: {}",
        root.display()
    );
    assert!(
        actual == expected,
        "unsliced archive members differ: {}",
        root.display()
    );
}

fn unsliced_members(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let members = archive_members(&dir.join("export.3mf"));
    assert!(
        !members
            .iter()
            .any(|(name, _)| name.ends_with(".gcode") || name.ends_with(".gcode.md5"))
    );
    let count = members.len();
    let members: BTreeMap<_, _> = members.into_iter().collect();
    assert_eq!(members.len(), count);
    fs::write(dir.join("project_settings.config"), &members[SETTINGS]).unwrap();
    members
}

fn assert_slot(raw: &[u8], slot: &Slot, exported: bool) {
    let config: Value = serde_json::from_slice(raw).unwrap();
    let (name, parent) = if matches!(slot, Slot::Unresolved) {
        (UNRESOLVED, UNRESOLVED)
    } else {
        (FILAMENT, "")
    };
    assert_eq!(config["filament_settings_id"], json!([name]));
    assert_eq!(config["inherits_group"], json!(["", parent, ""]));
    assert_eq!(config["different_settings_to_system"], json!(["", "", ""]));
    for (key, resolved, authored) in FIELDS {
        let expected = match slot {
            Slot::Authored => Some(json!([authored])),
            Slot::Omitted if exported => Some(json!([resolved])),
            Slot::Omitted | Slot::Unresolved => None,
        };
        assert_eq!(config.get(key), expected.as_ref(), "{key}");
    }
}
