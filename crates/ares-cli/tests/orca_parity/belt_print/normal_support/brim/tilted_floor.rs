use super::super::super::{
    organic_support::{matches_reference, native_slice, project, reference},
    rewrite_project,
};
use super::{ACROSS, Axis, OUTER_BRIM, fixture_on, positive_extrusions_for_role, tree_project};
use std::fmt::Write as _;

#[tokio::test]
async fn grid_support_clips_outer_brim_at_x35() {
    compare_combination("x35-grid", normal_input(Axis::X, "35", "grid")).await;
}

#[tokio::test]
async fn grid_support_clips_outer_brim_at_y45() {
    compare_combination("y45-grid", normal_input(Axis::Y, "45", "grid")).await;
}

#[tokio::test]
async fn snug_support_clips_outer_brim_at_y45() {
    compare_combination("y45-snug", normal_input(Axis::Y, "45", "snug")).await;
}

#[tokio::test]
async fn default_tree_support_clips_outer_brim_at_y30() {
    compare_combination("y30-default", tree_input("default")).await;
}

#[tokio::test]
async fn slim_tree_support_clips_outer_brim_at_y30() {
    compare_combination("y30-tree_slim", tree_input("tree_slim")).await;
}

pub(super) async fn compare_combination(name: &str, input: Vec<u8>) {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let support_only = project(
        &input,
        &[("brim_type", "no_brim"), ("brim_width", "0")],
        false,
    );
    let brim_only = project(&input, &[("enable_support", "0")], false);
    let cases = [
        ("support", support_only),
        ("brim", brim_only),
        ("both", input),
    ]
    .map(|(mode, input)| {
        let work = root.join(format!("{name}-{mode}"));
        let native = native_slice(&runner, &work, &input);
        (work, input, native)
    });
    let [(_, _, support), (_, _, brim), (_, _, both)] = &cases;
    assert!(
        positive_extrusions_for_role(both, "Support") > 0,
        "{root:?}"
    );
    assert!(
        positive_extrusions_for_role(support, "Support") > 0,
        "{root:?}"
    );
    assert_eq!(positive_extrusions_for_role(support, "Brim"), 0, "{root:?}");
    assert_eq!(positive_extrusions_for_role(brim, "Support"), 0, "{root:?}");
    let with_support = positive_extrusions_for_role(both, "Brim");
    let without_support = positive_extrusions_for_role(brim, "Brim");
    assert!(with_support > 0 && without_support > 0, "{root:?}");
    assert_ne!(
        with_support, without_support,
        "Native support changes the brim at {root:?}"
    );
    for (work, input, native) in cases {
        matches_reference(&native, &work, &input).await;
    }
}

fn normal_input(axis: Axis, angle: &str, style: &str) -> Vec<u8> {
    let mut edits = OUTER_BRIM.to_vec();
    edits.extend([
        ("belt_slice_rotation_angle", angle),
        ("support_style", style),
    ]);
    let input = fixture_on(ACROSS, axis, "0", &edits);
    match axis {
        Axis::X => input,
        Axis::Y => turn_placements(&input, "1 0 0 0 1 0 0 0 1"),
    }
}

fn tree_input(style: &str) -> Vec<u8> {
    let input = project(
        &tree_project(style, true),
        &[
            ("belt_slice_rotation", "y"),
            ("gcode_remap_x", "pos_z"),
            ("gcode_remap_y", "pos_y"),
            ("gcode_remap_z", "pos_x"),
        ],
        false,
    );
    turn_placements(&input, "0 1 0 -1 0 0 0 0 1")
}

fn turn_placements(input: &[u8], basis: &str) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "3D/3dmodel.model" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        assert_eq!(xml.matches("<item ").count(), 2);
        let mut turned = String::new();
        for line in xml.split_inclusive('\n') {
            if line.contains("<item ") {
                let (head, tail) = line.split_once(" transform=\"1 0 0 0 1 0 0 0 1 ").unwrap();
                let (translation, end) = tail.split_once('"').unwrap();
                let (x, y) = translation
                    .strip_suffix(" 0")
                    .unwrap()
                    .split_once(' ')
                    .unwrap();
                let rotated_x = 220 - y.parse::<i32>().unwrap();
                write!(
                    turned,
                    "{head} transform=\"{basis} {rotated_x} {x} 0\"{end}"
                )
                .unwrap();
            } else {
                turned.push_str(line);
            }
        }
        turned.into_bytes()
    })
}
