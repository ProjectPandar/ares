use super::super::super::{organic_support::project, rewrite_project};
use super::{
    ACROSS, AUTO_BRIM, Axis, OUTER_BRIM, fixture_on, tilted_floor::compare_combination,
    tree_project,
};
use std::fmt::Write as _;

#[tokio::test]
async fn normal_default_on_three_placements() {
    compare_combination(
        "normal-default-3-model",
        normal_input("default", &[155, 65, 110]),
    )
    .await;
}

#[tokio::test]
async fn snug_on_one_placement() {
    compare_combination("normal-snug-1-model", normal_input("snug", &[110])).await;
}

#[tokio::test]
async fn tree_default_with_model_rest() {
    compare_combination(
        "tree-default-2-model",
        tree_input("default", "0", &[155, 65]),
    )
    .await;
}

#[tokio::test]
async fn slim_on_one_placement() {
    compare_combination(
        "tree-tree_slim-1-plate",
        tree_input("tree_slim", "1", &[110]),
    )
    .await;
}

#[tokio::test]
async fn organic_on_three_placements() {
    compare_combination(
        "tree-organic-3-plate",
        tree_input("organic", "1", &[155, 65, 110]),
    )
    .await;
}

#[tokio::test]
async fn hybrid_with_model_rest() {
    compare_combination(
        "tree-tree_hybrid-2-model",
        tree_input("tree_hybrid", "0", &[155, 65]),
    )
    .await;
}

#[tokio::test]
async fn strong_with_plate_only_support() {
    compare_combination(
        "tree-tree_strong-2-plate",
        tree_input("tree_strong", "1", &[155, 65]),
    )
    .await;
}

#[tokio::test]
async fn auto_normal_default_on_three_placements() {
    compare_combination(
        "auto-normal-default-3-model",
        auto_normal_input("default", &[155, 65, 110]),
    )
    .await;
}

#[tokio::test]
async fn auto_snug_on_one_placement() {
    compare_combination(
        "auto-normal-snug-1-model",
        auto_normal_input("snug", &[110]),
    )
    .await;
}

#[tokio::test]
async fn auto_tree_default_with_model_rest() {
    compare_combination(
        "auto-tree-default-2-model",
        auto_tree_input("default", "0", &[155, 65]),
    )
    .await;
}

#[tokio::test]
async fn auto_slim_on_one_placement() {
    compare_combination(
        "auto-tree-tree_slim-1-plate",
        auto_tree_input("tree_slim", "1", &[110]),
    )
    .await;
}

#[tokio::test]
async fn auto_organic_on_three_placements() {
    compare_combination(
        "auto-tree-organic-3-plate",
        auto_tree_input("organic", "1", &[155, 65, 110]),
    )
    .await;
}

#[tokio::test]
async fn auto_hybrid_with_model_rest() {
    compare_combination(
        "auto-tree-tree_hybrid-2-model",
        auto_tree_input("tree_hybrid", "0", &[155, 65]),
    )
    .await;
}

#[tokio::test]
async fn auto_strong_with_plate_only_support() {
    compare_combination(
        "auto-tree-tree_strong-2-plate",
        auto_tree_input("tree_strong", "1", &[155, 65]),
    )
    .await;
}

fn normal_input(style: &str, positions: &[i32]) -> Vec<u8> {
    let mut edits = OUTER_BRIM.to_vec();
    edits.extend([
        ("support_style", style),
        ("support_on_build_plate_only", "0"),
    ]);
    at_positions(
        &fixture_on(ACROSS, Axis::X, "0", &edits),
        positions,
        100,
        16,
    )
}

fn tree_input(style: &str, plate_only: &str, positions: &[i32]) -> Vec<u8> {
    let input = project(
        &tree_project(style, true),
        &[("support_on_build_plate_only", plate_only)],
        false,
    );
    at_positions(&input, positions, 146, 2)
}

fn auto_normal_input(style: &str, positions: &[i32]) -> Vec<u8> {
    let mut edits = AUTO_BRIM.to_vec();
    edits.extend([
        ("support_style", style),
        ("support_on_build_plate_only", "0"),
    ]);
    at_positions(
        &fixture_on(ACROSS, Axis::X, "0", &edits),
        positions,
        100,
        16,
    )
}

fn auto_tree_input(style: &str, plate_only: &str, positions: &[i32]) -> Vec<u8> {
    let input = tree_input(style, plate_only, positions);
    rewrite_project(&input, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        config.insert("brim_type".to_owned(), serde_json::json!("auto_brim"));
        serde_json::to_vec(&config).unwrap()
    })
}

fn at_positions(input: &[u8], positions: &[i32], y: i32, first_uuid: usize) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        let updated = match name {
            "3D/3dmodel.model" => placements(
                std::str::from_utf8(&bytes).unwrap(),
                positions,
                y,
                first_uuid,
            ),
            "Metadata/model_settings.config" => {
                instances(std::str::from_utf8(&bytes).unwrap(), positions.len())
            }
            _ => return bytes,
        };
        updated.into_bytes()
    })
}

fn placements(xml: &str, positions: &[i32], y: i32, first_uuid: usize) -> String {
    let original = xml.lines().find(|line| line.contains("<item ")).unwrap();
    let (head, transform) = original
        .split_once(" transform=\"1 0 0 0 1 0 0 0 1 ")
        .unwrap();
    let (_, tail) = transform.split_once('"').unwrap();
    let mut updated = String::new();
    for (index, x) in positions.iter().enumerate() {
        let uuid = first_uuid + index;
        let head = head.replace(
            &format!("{first_uuid:08x}-b1ec"),
            &format!("{uuid:08x}-b1ec"),
        );
        write!(
            updated,
            "{head} transform=\"1 0 0 0 1 0 0 0 1 {x} {y} 0\"{tail}"
        )
        .unwrap();
    }
    let mut result = String::new();
    let mut inserted = false;
    for line in xml.split_inclusive('\n') {
        if line.contains("<item ") {
            if !inserted {
                result.push_str(&updated);
                inserted = true;
            }
        } else {
            result.push_str(line);
        }
    }
    result
}

fn instances(xml: &str, count: usize) -> String {
    let start = xml.find("<model_instance>").unwrap();
    let first_end =
        xml[start..].find("</model_instance>").unwrap() + start + "</model_instance>".len();
    let last_start = xml.rfind("<model_instance>").unwrap();
    let last_end = xml[last_start..].find("</model_instance>").unwrap()
        + last_start
        + "</model_instance>".len();
    let first = &xml[start..first_end];
    let expected = if last_start == start { 1 } else { 2 };
    assert_eq!(
        xml[start..last_end].matches("<model_instance>").count(),
        expected
    );
    let mut updated = xml[..start].to_owned();
    for index in 0..count {
        let instance = first
            .replace(
                "key=\"instance_id\" value=\"0\"",
                &format!("key=\"instance_id\" value=\"{index}\""),
            )
            .replace(
                "key=\"identify_id\" value=\"14\"",
                &format!("key=\"identify_id\" value=\"{}\"", 14 + index),
            );
        updated.push_str(&instance);
    }
    updated.push_str(&xml[last_end..]);
    updated
}
