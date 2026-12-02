use serde_json::{Value, json};

use super::{Witness, configure_filaments, with_tool_changes};
use crate::object_emission_cases::belt_print;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/distinct.3mf");

#[test]
fn prints_distinct_belt_objects_with_their_assigned_filaments() {
    let input = project(DISTINCT, 2, &[]);
    belt_print::compare_project_with_native("distinct-belt-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
        assert_no_purge(native);
    });
}

#[test]
fn prints_belt_copies_with_a_separate_solid_infill_filament() {
    let input = project(ACROSS, 2, &[("internal_solid_filament_id", "2")]);
    belt_print::compare_project_with_native("belt-role-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        assert_no_purge(native);
    });
}

#[test]
fn leaves_unused_filaments_unscheduled_across_belt_copies() {
    let input = project(ACROSS, 2, &[]);
    belt_print::compare_project_with_native("belt-copies-unused-filament", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.selections(), [0]);
        assert_no_purge(native);
    });
}

#[test]
fn prints_belt_copies_with_three_role_filaments() {
    let input = project(
        ACROSS,
        3,
        &[
            ("internal_solid_filament_id", "2"),
            ("inner_wall_filament_id", "3"),
        ],
    );
    belt_print::compare_project_with_native("belt-copies-three-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        assert_eq!(witness.tools("Inner wall"), [2]);
        assert_no_purge(native);
    });
}

#[test]
fn changes_filaments_across_belt_copies_with_unmarked_purge_enabled() {
    let input = project(
        ACROSS,
        2,
        &[
            ("internal_solid_filament_id", "2"),
            ("enable_belt_purge_tower", "1"),
        ],
    );
    belt_print::compare_project_with_native("belt-copies-unmarked-purge", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        assert_no_purge(native);
    });
}

#[test]
fn prints_a_marked_belt_object_with_its_filament_when_purge_is_off() {
    let input =
        belt_print::rewrite_project(&project(DISTINCT, 2, &[]), |member, bytes| {
            if member != "Metadata/model_settings.config" {
                return bytes;
            }
            std::str::from_utf8(&bytes).unwrap().replacen(
            "<object id=\"4\">",
            "<object id=\"4\">\n    <metadata key=\"belt_purge_tower_object\" value=\"1\"/>",
            1,
        ).into_bytes()
        });
    belt_print::compare_project_with_native("belt-filaments-idle-marker", input, |native| {
        assert_eq!(Witness::of(native).tools("Outer wall"), [0, 1]);
        assert_no_purge(native);
    });
}

#[test]
fn plate_events_switch_filaments_for_belt_copies() {
    let input = with_tool_changes(project(ACROSS, 2, &[]), &[(72, 2), (74, 1)]);
    belt_print::compare_project_with_native("belt-copies-tool-events", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
        assert_eq!(witness.selections(), [0, 1, 0]);
        assert_no_purge(native);
    });
}

fn project(input: &[u8], slots: usize, edits: &[(&str, &str)]) -> Vec<u8> {
    belt_print::rewrite_project(input, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, Value> =
                serde_json::from_slice(&bytes).unwrap();
            configure_filaments(&mut config, slots);
            config.insert("enable_belt_purge_tower".into(), json!("0"));
            config.extend(
                edits
                    .iter()
                    .map(|&(key, value)| (key.to_owned(), json!(value))),
            );
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" if input == DISTINCT => {
            let config = std::str::from_utf8(&bytes).unwrap();
            let (first, second) = config.split_once("<object id=\"4\">").unwrap();
            let second = second.replacen(
                "key=\"extruder\" value=\"1\"",
                "key=\"extruder\" value=\"2\"",
                1,
            );
            format!("{first}<object id=\"4\">{second}").into_bytes()
        }
        _ => bytes,
    })
}

fn assert_no_purge(native: &str) {
    for marker in [
        ";TYPE:Prime tower\n",
        "; WIPE_TOWER_START\n",
        "; PURGING FINISHED\n",
    ] {
        assert!(!native.contains(marker), "unexpected {marker}");
    }
}
