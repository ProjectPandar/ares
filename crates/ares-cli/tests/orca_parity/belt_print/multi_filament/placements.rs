use serde_json::{Value, json};

use super::{Witness, configure_filaments};
use crate::object_emission_cases::belt_print;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/distinct.3mf");

#[test]
fn prints_distinct_belt_objects_with_their_assigned_filaments() {
    let input = project(DISTINCT, false);
    belt_print::compare_project_with_native("distinct-belt-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
        assert_no_purge(native);
    });
}

#[test]
fn prints_belt_copies_with_a_separate_solid_infill_filament() {
    let input = project(ACROSS, true);
    belt_print::compare_project_with_native("belt-role-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        assert_no_purge(native);
    });
}

#[test]
fn rejects_multiple_belt_copies_with_an_unused_second_slot() {
    belt_print::rejects_project(Some("multi_placement_materials"), project(ACROSS, false));
}

fn project(input: &[u8], split_roles: bool) -> Vec<u8> {
    belt_print::rewrite_project(input, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, Value> =
                serde_json::from_slice(&bytes).unwrap();
            configure_filaments(&mut config, 2);
            config.insert("enable_belt_purge_tower".into(), json!("0"));
            if split_roles {
                config.insert("internal_solid_filament_id".into(), json!("2"));
            }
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
