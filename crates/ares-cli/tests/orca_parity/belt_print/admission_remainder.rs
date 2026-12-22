use super::volumes::{Volume, with_volumes};
use super::{compare_project_with_native, multi_filament, rewrite_project};
use serde_json::{Map, Value, json};

const ACROSS: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
const STOCK_SINGLE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const STOCK_MULTIPART: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-multipart-one-slot.3mf");
const INDEPENDENT: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/independent-heads-standard.3mf");
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

#[test]
fn cuts_three_negative_volumes_on_a_single_belt_placement() {
    let cutter = |offset| Volume {
        subtype: "negative_part",
        scale: [1.0; 3],
        offset,
        options: &[("wall_loops", "3")],
    };
    let input = with_volumes(
        STOCK_SINGLE,
        &[
            cutter([2.0, 6.0, 0.0]),
            cutter([-7.0, -6.0, 0.0]),
            cutter([4.0, 2.0, 0.0]),
        ],
    );
    compare_project_with_native("belt-three-negative-volumes", input, |native| {
        assert!(
            native
                .lines()
                .filter(|line| line.starts_with("G1 "))
                .count()
                > 100,
            "Native did not slice the three-cutter project"
        );
    });
}

#[test]
fn clamps_out_of_range_part_extruder_on_a_single_slot_belt() {
    let input = rewrite_project(STOCK_MULTIPART, |name, bytes| {
        if name != MODEL_SETTINGS {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let part = "<part id=\"3\" subtype=\"normal_part\">";
        assert_eq!(xml.matches(part).count(), 1);
        xml.replacen(
            part,
            &format!("{part}<metadata key=\"extruder\" value=\"2\"/>"),
            1,
        )
        .into_bytes()
    });
    compare_project_with_native("belt-part-extruder-two-one-slot", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line.starts_with("; filament used [mm] = ") && !line.contains(','))
        );
        assert!(!native.lines().any(|line| line.starts_with("T1")));
    });
}

#[test]
fn slices_two_configured_heads_when_the_second_head_is_unused() {
    let input = rewrite_project(INDEPENDENT, |name, bytes| {
        if name != MODEL_SETTINGS {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let second = "<metadata key=\"extruder\" value=\"2\"/>";
        assert_eq!(xml.matches(second).count(), 1);
        xml.replace(second, "<metadata key=\"extruder\" value=\"1\"/>")
            .into_bytes()
    });
    compare_project_with_native("belt-two-heads-one-used", input, |native| {
        assert!(native.lines().any(|line| line.starts_with("T0")));
        assert!(!native.lines().any(|line| line.starts_with("T1")));
    });
}

#[test]
fn slices_plate_only_organic_tree_with_an_idle_slot_on_two_placements() {
    let input = two_slot_project(&[
        ("enable_support", json!("1")),
        ("support_type", json!("tree(auto)")),
        ("support_style", json!("organic")),
        ("support_on_build_plate_only", json!("1")),
    ]);
    compare_project_with_native("belt-organic-tree-idle-slot", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "; support_type = tree(auto)")
        );
        assert!(
            native
                .lines()
                .any(|line| line == "; support_style = organic")
        );
        assert!(!native.lines().any(|line| line.starts_with("T1")));
    });
}

#[test]
fn slices_support_and_outer_brim_with_an_idle_slot_on_two_placements() {
    let input = two_slot_project(&[
        ("enable_support", json!("1")),
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
    ]);
    compare_project_with_native("belt-support-brim-idle-slot", input, |native| {
        assert!(native.contains(";TYPE:Support"));
        assert!(native.contains(";TYPE:Brim"));
        assert!(!native.lines().any(|line| line.starts_with("T1")));
    });
}

#[test]
fn slices_outer_brim_with_an_idle_slot_on_two_placements() {
    let input = two_slot_project(&[
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
    ]);
    compare_project_with_native("belt-outer-brim-idle-slot", input, |native| {
        assert!(native.contains(";TYPE:Brim"));
        assert!(!native.lines().any(|line| line.starts_with("T1")));
    });
}

fn two_slot_project(edits: &[(&str, Value)]) -> Vec<u8> {
    rewrite_project(ACROSS, |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        multi_filament::configure_filaments(&mut config, 2);
        config.insert("enable_belt_purge_tower".into(), json!("0"));
        for (key, value) in edits {
            config.insert((*key).into(), value.clone());
        }
        serde_json::to_vec(&config).unwrap()
    })
}
