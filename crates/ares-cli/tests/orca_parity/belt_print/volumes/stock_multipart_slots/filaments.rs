use super::super::super::{
    organic_support::{matches_reference, native_slice, reference},
    rewrite_project,
};
use super::{MULTIPART_SLOT_2, MULTIPART_TWO_SLOTS, SINGLE_PART_TWO_SLOTS, uses_only_slot};
use crate::native_wall_clock::result_comparison_bytes;
use Tools::{Both, Only};
use std::fs;

#[path = "precise_seam.rs"]
mod precise_seam;

const OUTER_WALL: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-two-slots-outer-wall.3mf"
);
const SEPARATE_PARTS: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-two-slots-separate-parts.3mf"
);
const ALL_FEATURES: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-two-slots-all-features.3mf"
);
const FEATURES: &[&str] = &[
    "outer_wall",
    "inner_wall",
    "top_surface",
    "bottom_surface",
    "sparse_infill",
    "internal_solid",
];

#[tokio::test]
async fn uses_the_second_slot_for_outer_walls() {
    compare("saved-feat-multi", OUTER_WALL.to_vec(), Both(1)).await;
}

#[tokio::test]
async fn uses_the_first_slot_for_outer_walls() {
    compare(
        "outer-multipart-two-slots-slot2",
        select(MULTIPART_SLOT_2, &FEATURES[..1], 1),
        Both(0),
    )
    .await;
}

#[tokio::test]
async fn prints_the_second_part_on_the_second_slot() {
    compare("saved-mixed-assignments", SEPARATE_PARTS.to_vec(), Both(0)).await;
}

#[tokio::test]
async fn prints_the_second_part_on_the_first_slot() {
    compare(
        "part-multipart-two-slots-slot2",
        second_part(MULTIPART_SLOT_2, 1),
        Both(1),
    )
    .await;
}

#[tokio::test]
async fn uses_only_the_second_slot_when_all_features_override_the_object() {
    compare("saved-feat-solo", ALL_FEATURES.to_vec(), Only(1)).await;
}

#[tokio::test]
async fn uses_only_the_first_slot_when_all_features_override_the_object() {
    compare(
        "allfeatures-multipart-two-slots-slot2",
        select(MULTIPART_SLOT_2, FEATURES, 1),
        Only(0),
    )
    .await;
}

#[tokio::test]
async fn keeps_both_parts_on_the_first_slot_by_default() {
    compare(
        "saved-multipart-two-slots",
        MULTIPART_TWO_SLOTS.to_vec(),
        Only(0),
    )
    .await;
}

#[tokio::test]
async fn keeps_both_parts_on_the_second_slot_by_default() {
    compare(
        "saved-multipart-two-slots-slot2",
        MULTIPART_SLOT_2.to_vec(),
        Only(1),
    )
    .await;
}

#[tokio::test]
async fn keeps_a_matching_second_part_assignment_on_the_first_slot() {
    compare(
        "control-matching-parts",
        second_part(SEPARATE_PARTS, 1),
        Only(0),
    )
    .await;
}

#[tokio::test]
async fn keeps_matching_feature_assignments_on_the_first_slot() {
    compare(
        "control-matching-features",
        select(ALL_FEATURES, FEATURES, 1),
        Only(0),
    )
    .await;
}

#[tokio::test]
async fn keeps_a_matching_outer_wall_assignment_on_the_first_slot() {
    compare(
        "control-matching-outer",
        select(OUTER_WALL, &FEATURES[..1], 1),
        Only(0),
    )
    .await;
}

#[tokio::test]
async fn changes_tools_for_the_outer_wall_of_a_single_part() {
    compare(
        "control-single-part-outer",
        select(SINGLE_PART_TWO_SLOTS, &FEATURES[..1], 2),
        Both(1),
    )
    .await;
}

#[tokio::test]
async fn uses_only_the_second_slot_for_all_features_of_a_single_part() {
    compare(
        "control-single-part-all",
        select(SINGLE_PART_TWO_SLOTS, FEATURES, 2),
        Only(1),
    )
    .await;
}

#[tokio::test]
async fn selects_the_outer_wall_filament_with_a_larger_nozzle() {
    let input =
        include_bytes!("../../../../../../../tests/parity/belt-placement/two-part-wide-nozzle.3mf");
    compare("wide-nozzle", input.to_vec(), Both(1)).await;
}

#[tokio::test]
async fn alternates_petg_slots_between_parts_without_a_brim() {
    let input =
        include_bytes!("../../../../../../../tests/parity/belt-placement/two-part-petg.3mf");
    compare("petg", input.to_vec(), Tools::AlternatingPairs(11)).await;
}

#[tokio::test]
async fn selects_the_outer_wall_filament_with_a_custom_printer_name() {
    let input =
        include_bytes!("../../../../../../../tests/parity/belt-placement/two-part-renamed.3mf");
    compare("renamed", input.to_vec(), Both(1)).await;
}

enum Tools {
    Only(usize),
    Both(usize),
    AlternatingPairs(usize),
}

async fn compare(name: &str, input: Vec<u8>, tools: Tools) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(name);
    let native = native_slice(&runner, &work, &input);
    match tools {
        Only(slot) => uses_only_slot(&native, slot, 2),
        Both(first) => uses_both_slots(&native, first),
        Tools::AlternatingPairs(count) => {
            uses_both_slots(&native, 0);
            let tools = native.lines().filter(|line| matches!(*line, "T0" | "T1"));
            assert!(tools.eq((0..count).flat_map(|_| ["T0", "T1"])));
            assert!(native.lines().any(|line| line == "; brim_type = no_brim"));
        }
    }
    matches_reference(&native, &work, &input).await;
    let expected = result_comparison_bytes(&fs::read(work.join("native/result.json")).unwrap());
    let actual = result_comparison_bytes(&fs::read(work.join("out/result.json")).unwrap());
    assert_eq!(actual, expected, "{work:?}");
}

fn uses_both_slots(native: &str, first: usize) {
    let tools = native.lines().filter(|line| matches!(*line, "T0" | "T1"));
    let expected = if first == 0 {
        ["T0", "T1"]
    } else {
        ["T1", "T0"]
    };
    assert!(tools.take(2).eq(expected));
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .expect("Native filament usage");
    let (one, two) = usage.split_once(',').unwrap();
    for amount in [one, two] {
        assert!(amount.trim().parse::<f64>().unwrap() > 0.0, "{usage}");
    }
}

fn select(project: &[u8], features: &[&str], slot: usize) -> Vec<u8> {
    rewrite_project(project, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings = String::from_utf8(bytes).unwrap();
        for feature in features {
            let key = format!(r#""{feature}_filament_id": ""#);
            let start = settings.find(&key).unwrap() + key.len();
            settings.replace_range(start..start + 1, &slot.to_string());
        }
        settings.into_bytes()
    })
}

fn second_part(project: &[u8], slot: usize) -> Vec<u8> {
    rewrite_project(project, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let (prefix, last) = xml.rsplit_once("<part ").unwrap();
        let assignment = format!(r#"<metadata key="extruder" value="{slot}"/>"#);
        let old = r#"<metadata key="extruder" value="2"/>"#;
        let updated = if last.contains(old) {
            last.replace(old, &assignment)
        } else {
            last.replace("</part>", &format!("{assignment}</part>"))
        };
        format!("{prefix}<part {updated}").into_bytes()
    })
}
