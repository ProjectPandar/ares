use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{Witness, configure_filaments, with_tool_changes};
use crate::object_emission_cases::belt_print;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/distinct.3mf");

#[test]
fn prints_distinct_belt_objects_with_their_assigned_filaments() {
    let input = distinct_brim_project(&[]);
    belt_print::compare_project_with_native("distinct-belt-filaments", input, |native| {
        assert_distinct_tools_by_half(native, "Outer wall");
        assert!(Witness::of(native).tools("Brim").is_empty());
        assert_no_purge(native);
        let (before_swap, _) = distinct_tool_swap(native);
        assert_eq!(
            before_swap.lines().next_back(),
            Some("G1 X154 Y52.063 Z145.828 F9000"),
            "Native lifts at the known position before swapping"
        );
    });
}

#[test]
fn prints_each_outer_brim_with_its_owners_tool() {
    let input = distinct_brim_project(&[("brim_type", "outer_only"), ("brim_width", "4")]);
    belt_print::compare_project_with_native("distinct-belt-outer-brims", input, |native| {
        assert_distinct_tools_by_half(native, "Outer wall");
        assert_distinct_tools_by_half(native, "Brim");
        assert_no_purge(native);
    });
}

fn distinct_brim_project(edits: &[(&str, &str)]) -> Vec<u8> {
    belt_print::rewrite_project(&project(DISTINCT, 2, edits), |member, bytes| {
        if member != "Metadata/model_settings.config" {
            return bytes;
        }
        let mut xml = String::from_utf8(bytes).unwrap();
        for slot in [1, 2] {
            let assignment = format!(r#"<metadata key="extruder" value="{slot}"/>"#);
            assert_eq!(xml.matches(&assignment).count(), 1);
            let wall = format!(r#"<metadata key="outer_wall_filament_id" value="{slot}"/>"#);
            xml = xml.replacen(&assignment, &format!("{assignment}\n    {wall}"), 1);
        }
        xml.into_bytes()
    })
}

fn assert_distinct_tools_by_half(native: &str, expected_role: &str) {
    let (mut x, mut tool, mut role) = (None, None, "");
    let mut used = [BTreeSet::new(), BTreeSet::new()];
    for line in native
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(kind) = line.strip_prefix(";TYPE:") {
            role = kind;
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        match words.next() {
            Some("G0" | "G1" | "G2" | "G3") => {
                if let Some(next) =
                    words.find_map(|word| word.strip_prefix('X')?.parse::<f64>().ok())
                {
                    x = Some(next);
                }
            }
            Some(command) => {
                if let Some(selected) = command.strip_prefix('T').and_then(|id| id.parse().ok()) {
                    tool = Some(selected);
                }
            }
            None => {}
        }
        if role == expected_role && super::extrudes(line) {
            let side = usize::from(x.expect("Native extrusion position is known") >= 110.0);
            used[side].insert(tool.expect("Native extrusion tool is selected"));
        }
    }
    assert_eq!(
        used,
        [BTreeSet::from([0]), BTreeSet::from([1])],
        "Native {expected_role} tools by bed half"
    );
}

#[test]
fn eager_lift_near_height_skips_move_at_unknown_position() {
    compare_near_height(
        "belt-eager-lift-unknown",
        true,
        "G1 X55 Y.586 Z145.828 F9000",
    );
}

#[test]
fn eager_lift_near_height_with_hop_disabled() {
    compare_near_height(
        "belt-eager-lift-no-hop",
        false,
        "G1 X55 Y.186 Z145.263 F9000",
    );
}

fn compare_near_height(name: &str, hop: bool, approach: &str) {
    let input = belt_print::rewrite_project(&project(DISTINCT, 2, &[]), |member, bytes| {
        if member == "3D/3dmodel.model" {
            let model = std::str::from_utf8(&bytes).unwrap();
            assert_eq!(model.matches("65 65 0\"").count(), 1);
            return model.replace("65 65 0\"", "65 145 0\"").into_bytes();
        }
        if member == "Metadata/project_settings.config" && !hop {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["z_hop"] = json!(["0"]);
            config["filament_z_hop"] = json!(["0", "0"]);
            return serde_json::to_vec(&config).unwrap();
        }
        bytes
    });
    belt_print::compare_project_with_native(name, input, |native| {
        let (before_swap, after_swap) = distinct_tool_swap(native);
        assert_eq!(
            before_swap.lines().next_back(),
            Some("; filament end gcode "),
            "Native skips the eager move before the first swap"
        );
        let (_, before_swap) = before_swap.split_once(";LAYER_CHANGE\n").unwrap();
        assert!(!before_swap.lines().any(is_xyz_move));
        let (_, after_selection) = after_swap.split_once("\nT0\n").unwrap();
        assert_eq!(
            after_selection.lines().find(|line| is_xyz_move(line)),
            Some(approach)
        );
    });
}

fn distinct_tool_swap(gcode: &str) -> (&str, &str) {
    assert_eq!(Witness::of(gcode).tools("Outer wall"), [0, 1]);
    assert_no_purge(gcode);
    assert!(!gcode.contains(";TYPE:Brim\n"));
    let (_, after_selection) = gcode.split_once("\nT1\n").unwrap();
    after_selection.split_once("; swap 1 -> 0\n").unwrap()
}

fn is_xyz_move(line: &str) -> bool {
    let mut words = line.split_ascii_whitespace();
    matches!(words.next(), Some("G0" | "G1" | "G2" | "G3"))
        && words
            .take_while(|word| !word.starts_with(';'))
            .any(|word| word.starts_with(['X', 'Y', 'Z']))
}

#[test]
fn prints_belt_copies_with_a_separate_solid_infill_filament() {
    let input = project(ACROSS, 2, &[("internal_solid_filament_id", "2")]);
    belt_print::compare_project_with_native("belt-role-filaments", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        assert!(witness.tools("Brim").is_empty());
        assert_no_purge(native);
    });
}

#[test]
fn prints_shared_outer_brim_with_two_used_slots() {
    let input = project(
        ACROSS,
        2,
        &[
            ("internal_solid_filament_id", "2"),
            ("brim_type", "outer_only"),
            ("brim_width", "4"),
        ],
    );
    belt_print::compare_project_with_native("belt-shared-tool-outer-brim", input, |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.tools("Brim"), [0]);
        assert_eq!(witness.tools("Outer wall"), [0]);
        assert_eq!(witness.tools("Internal solid infill"), [1]);
        let mut brim = false;
        let mut printed = [false; 2];
        for line in native
            .lines()
            .take_while(|line| *line != "; CONFIG_BLOCK_START")
        {
            if let Some(role) = line.strip_prefix(";TYPE:") {
                brim = role == "Brim";
            }
            if brim
                && super::extrudes(line)
                && let Some(x) = line
                    .split_ascii_whitespace()
                    .take_while(|word| !word.starts_with(';'))
                    .find_map(|word| word.strip_prefix('X')?.parse::<f64>().ok())
            {
                printed[usize::from(x > 110.0)] = true;
            }
        }
        assert_eq!(printed, [true; 2], "Native extrudes brim on both copies");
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
