use std::{fs, path::Path};

use regex::Regex;
use serde_json::{Value, json};

use super::super::super::{
    organic_support::{matches_reference, native_slice, reference},
    rewrite_project,
};
use super::uses_only_slot;
use crate::native_wall_clock::result_comparison_bytes;

const ONE_SLOT: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-two-parts-cutter-one-slot.3mf"
);
const TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../../tests/parity/belt-placement/ir3-v2-two-parts-cutter-two-slots.3mf"
);

#[derive(Clone, Copy, Debug)]
enum Layout {
    CutterBetween,
    CutterLast,
    ThreeParts,
    WithoutCutter,
    WithoutLastPart,
    TwoCutters,
    TwoPlacements,
}

#[tokio::test]
async fn cuts_the_first_part_before_the_second_part_on_one_slot() {
    compare(1, Layout::CutterBetween).await;
}

#[tokio::test]
async fn cuts_the_first_part_before_the_second_part_using_only_slot_two() {
    compare(2, Layout::CutterBetween).await;
}

#[tokio::test]
async fn cuts_after_both_parts_on_one_slot() {
    compare(1, Layout::CutterLast).await;
}

#[tokio::test]
async fn cuts_after_both_parts_using_only_slot_two() {
    compare(2, Layout::CutterLast).await;
}

#[tokio::test]
async fn prints_the_middle_volume_as_a_part_on_one_slot() {
    compare(1, Layout::ThreeParts).await;
}

#[tokio::test]
async fn prints_the_middle_volume_as_a_part_using_only_slot_two() {
    compare(2, Layout::ThreeParts).await;
}

#[tokio::test]
async fn prints_both_parts_without_a_cutter_on_one_slot() {
    compare(1, Layout::WithoutCutter).await;
}

#[tokio::test]
async fn prints_both_parts_without_a_cutter_using_only_slot_two() {
    compare(2, Layout::WithoutCutter).await;
}

#[tokio::test]
async fn cuts_one_part_on_one_slot() {
    compare(1, Layout::WithoutLastPart).await;
}

#[tokio::test]
async fn cuts_one_part_using_only_slot_two() {
    compare(2, Layout::WithoutLastPart).await;
}

#[tokio::test]
async fn keeps_the_disjoint_second_cutter_out_of_the_print_on_one_slot() {
    compare(1, Layout::TwoCutters).await;
}

#[tokio::test]
async fn keeps_the_disjoint_second_cutter_out_of_the_print_using_only_slot_two() {
    compare(2, Layout::TwoCutters).await;
}

#[tokio::test]
async fn cuts_both_placements_on_one_slot() {
    compare(1, Layout::TwoPlacements).await;
}

#[tokio::test]
async fn cuts_both_placements_using_only_slot_two() {
    compare(2, Layout::TwoPlacements).await;
}

async fn compare(slots: usize, layout: Layout) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(format!("{layout:?}-{slots}"));
    let input = project(if slots == 1 { ONE_SLOT } else { TWO_SLOTS }, layout);
    let native = native_slice(&runner, &work, &input);
    if slots == 2 {
        uses_only_slot(&native, 1, slots);
    }
    matches_reference(&native, &work, &input).await;
    let placements = if matches!(layout, Layout::TwoPlacements) {
        2
    } else {
        1
    };
    let expected = report(&work.join("native/result.json"), placements);
    let actual = report(&work.join("out/result.json"), placements);
    assert_eq!(actual, expected, "{work:?}");
}

fn report(path: &Path, placements: usize) -> Value {
    let bytes = result_comparison_bytes(&fs::read(path).unwrap());
    let mut report: Value = serde_json::from_slice(&bytes).unwrap();
    // The belt floor diagnostic also occurs with the cutter removed. Isolate
    // only that exact notice and its per-plate text, once per placement.
    let text = "It seems object cube10.stl has floating regions. Please re-orient the object or enable support generation.";
    let warning = json!({"class": "slicing_warning_non_critical", "plate_id": 1, "text": text});
    if report["warnings"] == Value::Array(vec![warning; placements])
        && report["sliced_plates"][0]["warning_message"] == text
    {
        report["warnings"] = json!([]);
        report["sliced_plates"][0]["warning_message"] = json!("");
    }
    report
}

const MODEL: &str = "3D/3dmodel.model";
const PARTS: &str = "Metadata/model_settings.config";
const MESH: &str = "3D/Objects/cube10.stl_1.model";

fn project(input: &[u8], layout: Layout) -> Vec<u8> {
    if matches!(layout, Layout::CutterBetween) {
        return input.to_vec();
    }
    rewrite_project(input, |name, bytes| {
        if !matches!(name, MODEL | PARTS | MESH) {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        match (layout, name) {
            (Layout::ThreeParts, PARTS) => xml.replace("negative_part", "normal_part"),
            (Layout::TwoCutters, PARTS) => xml.replace(
                r#"id="3" subtype="normal_part""#,
                r#"id="3" subtype="negative_part""#,
            ),
            (Layout::WithoutCutter, _) => remove_volume(&xml, name, 2),
            (Layout::WithoutLastPart, _) => remove_volume(&xml, name, 3),
            (Layout::CutterLast, MODEL | PARTS) => {
                let pair = format!("({})({})", record(name, 2), record(name, 3));
                Regex::new(&pair)
                    .unwrap()
                    .replace(&xml, "$2$1")
                    .into_owned()
            }
            (Layout::TwoPlacements, MODEL) => duplicate(
                &xml,
                r"  <item [^>]*/>",
                [
                    ("00000004-b1ec", "00000005-b1ec"),
                    ("155 100 0", "195 100 0"),
                ],
            ),
            (Layout::TwoPlacements, PARTS) => duplicate(
                &xml,
                r"(?s)    <model_instance>.*?</model_instance>",
                [
                    (r#"instance_id" value="0""#, r#"instance_id" value="1""#),
                    (r#"identify_id" value="14""#, r#"identify_id" value="15""#),
                ],
            ),
            _ => xml,
        }
        .into_bytes()
    })
}

fn record(name: &str, id: u8) -> String {
    match name {
        MODEL => format!(r#"    <component [^>]*objectid="{id}"[^>]*/>\n"#),
        PARTS => format!(r#"(?s:    <part id="{id}".*?</part>\n)"#),
        MESH => format!(r#"(?s:  <object id="{id}".*?</object>\n)"#),
        _ => unreachable!(),
    }
}

fn remove_volume(xml: &str, name: &str, id: u8) -> String {
    Regex::new(&record(name, id))
        .unwrap()
        .replace(xml, "")
        .into_owned()
}

fn duplicate(xml: &str, pattern: &str, edits: [(&str, &str); 2]) -> String {
    let original = Regex::new(pattern).unwrap().find(xml).unwrap().as_str();
    let mut copy = original.to_owned();
    for (old, new) in edits {
        copy = copy.replace(old, new);
    }
    xml.replace(original, &format!("{original}\n{copy}"))
}
