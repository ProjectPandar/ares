//! Custom G-code placeholder definitions and specific map against the pinned
//! `PrintConfig.cpp` reference program.
use ares_core::custom_gcode::{
    PlaceholderList, custom_gcode_definition_table, custom_gcode_specific_placeholders,
};
use serde_json::Value;
use std::process::Command;

use crate::native_environment::binary;

fn check_list(oracle: &Value, name: &str, list: PlaceholderList) {
    let expected = oracle[name].as_array().unwrap();
    let actual: Vec<_> = custom_gcode_definition_table()
        .iter()
        .filter(|def| def.list == list)
        .collect();
    assert_eq!(actual.len(), expected.len(), "{name} count");
    for (at, (reference, ours)) in expected.iter().zip(actual).enumerate() {
        assert_eq!(reference["key"], ours.key, "{name}[{at}] key");
        assert_eq!(
            reference["type"],
            ours.kind.config_name(),
            "{name}[{at}] type"
        );
        assert_eq!(reference["label"], ours.label, "{name}[{at}] label");
        assert_eq!(
            reference["full_label"], ours.full_label,
            "{name}[{at}] full_label"
        );
        assert_eq!(reference["tooltip"], ours.tooltip, "{name}[{at}] tooltip");
    }
}

#[test]
fn custom_gcode_placeholder_table_and_specific_map_match_the_program() {
    let Some(program) = binary("ARES_ORCA_GCODE_PLACEHOLDERS_BIN") else {
        return;
    };
    let output = Command::new(program).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let oracle: Value = serde_json::from_slice(&output.stdout).unwrap();

    let reference_map = oracle["specific_placeholders"].as_object().unwrap();
    let ours = custom_gcode_specific_placeholders();
    assert_eq!(reference_map.len(), ours.len());
    for (entry, (key, placeholders)) in ours.iter().zip(reference_map) {
        assert_eq!(entry.key, key);
        let expected: Vec<_> = placeholders
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        assert_eq!(entry.placeholders, expected.as_slice(), "{key}");
    }

    check_list(&oracle, "specific_definitions", PlaceholderList::Specific);
    check_list(
        &oracle,
        "ro_slicing_states",
        PlaceholderList::ReadOnlySlicingStates,
    );
    check_list(
        &oracle,
        "rw_slicing_states",
        PlaceholderList::ReadWriteSlicingStates,
    );
    check_list(
        &oracle,
        "other_slicing_states",
        PlaceholderList::OtherSlicingStates,
    );
    check_list(
        &oracle,
        "print_statistics",
        PlaceholderList::PrintStatistics,
    );
    check_list(&oracle, "objects_info", PlaceholderList::ObjectsInfo);
    check_list(&oracle, "dimensions", PlaceholderList::Dimensions);
    check_list(&oracle, "temperatures", PlaceholderList::Temperatures);
    check_list(&oracle, "timestamps", PlaceholderList::Timestamps);
    check_list(&oracle, "other_presets", PlaceholderList::OtherPresets);
}
