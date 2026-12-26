use super::{compare_project_with_native, rewrite_project};
use serde_json::{Map, Value, json};

const WALL_MODIFIER: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-only.3mf");
const CUTTER_MODIFIER: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-cutter-then-wall-modifier.3mf"
);
const MODIFIER_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-modifier-two-slots.3mf");
const BLOCKER_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-grid-blocker-two-slots.3mf");
const ENFORCER_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-grid-enforcer-two-slots.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-tree-support/organic-cantilever.3mf");
const STAGGERED: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/staggered.3mf");
const DISTINCT_TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-two-slots.3mf"
);
const TWO_SLOTS_SEPARATE_PARTS: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-slots-separate-parts.3mf"
);
const SETTINGS: &str = "Metadata/project_settings.config";

fn with_settings(fixture: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
    rewrite_project(fixture, |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        for (key, value) in edits {
            config.insert((*key).into(), value.clone());
        }
        serde_json::to_vec(&config).unwrap()
    })
}

#[test]
fn slices_belt_modifier_and_cutter_with_normal_and_tree_support() {
    let normal_grid = [
        ("wall_generator", json!("classic")),
        ("enable_support", json!("1")),
        ("support_type", json!("normal(auto)")),
        ("support_style", json!("grid")),
    ];
    let tree_organic = [
        ("wall_generator", json!("classic")),
        ("enable_support", json!("1")),
        ("support_type", json!("tree(auto)")),
        ("support_style", json!("organic")),
        ("support_threshold_angle", json!("55")),
    ];
    for (name, fixture, edits) in [
        ("belt-mod-normal-grid", WALL_MODIFIER, &normal_grid[..]),
        ("belt-mod-tree-organic", WALL_MODIFIER, &tree_organic[..]),
        (
            "belt-cutter-mod-normal-grid",
            CUTTER_MODIFIER,
            &normal_grid[..],
        ),
        (
            "belt-cutter-mod-tree-organic",
            CUTTER_MODIFIER,
            &tree_organic[..],
        ),
        (
            "belt-mod-two-slots-normal-grid",
            MODIFIER_TWO_SLOTS,
            &normal_grid[..],
        ),
    ] {
        compare_project_with_native(name, with_settings(fixture, edits), |native| {
            assert!(
                native.lines().any(|line| line.starts_with(";TYPE:Support")),
                "Native emitted no support for {name}"
            );
        });
    }
}

#[test]
fn slices_belt_tree_strong_without_build_plate_only() {
    let input = with_settings(
        CANTILEVER,
        &[
            ("wall_generator", json!("classic")),
            ("enable_support", json!("1")),
            ("support_type", json!("tree(auto)")),
            ("support_style", json!("tree_strong")),
            ("support_on_build_plate_only", json!("0")),
        ],
    );
    compare_project_with_native("belt-tree-strong-model-landing", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "; support_style = tree_strong")
        );
        assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
    });
}

#[test]
fn slices_belt_support_blocker_with_snug_normal_support() {
    let input = with_settings(
        BLOCKER_TWO_SLOTS,
        &[
            ("wall_generator", json!("classic")),
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("snug")),
        ],
    );
    compare_project_with_native("belt-blocker-snug-support", input, |native| {
        assert!(native.lines().any(|line| line == "; support_style = snug"));
        assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
    });
}

#[test]
fn slices_belt_support_enforcer_with_manual_organic_tree_support() {
    let input = with_settings(
        ENFORCER_TWO_SLOTS,
        &[
            ("wall_generator", json!("classic")),
            ("enable_support", json!("1")),
            ("support_type", json!("tree(manual)")),
            ("support_style", json!("organic")),
        ],
    );
    compare_project_with_native("belt-enforcer-tree-manual-organic", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "; support_type = tree(manual)")
        );
        assert!(
            native
                .lines()
                .any(|line| line == "; support_style = organic")
        );
    });
}

#[test]
fn slices_belt_staggered_placements_with_tree_support_styles() {
    for style in ["organic", "tree_hybrid", "tree_strong"] {
        let input = with_settings(
            STAGGERED,
            &[
                ("wall_generator", json!("classic")),
                ("enable_support", json!("1")),
                ("support_type", json!("tree(auto)")),
                ("support_style", json!(style)),
            ],
        );
        compare_project_with_native(&format!("belt-staggered-{style}"), input, |native| {
            assert!(
                native
                    .lines()
                    .any(|line| line == "; support_type = tree(auto)")
            );
            assert!(
                native
                    .lines()
                    .any(|line| line == format!("; support_style = {style}"))
            );
        });
    }
}

#[test]
fn slices_belt_two_slot_distinct_objects_with_support_and_brim() {
    let input = with_settings(
        DISTINCT_TWO_SLOTS,
        &[
            ("wall_generator", json!("classic")),
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
            ("brim_type", json!("outer_only")),
            ("brim_width", json!("4")),
        ],
    );
    compare_project_with_native("belt-two-slot-distinct-support-brim", input, |native| {
        assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
        assert!(native.contains(";TYPE:Brim"));
    });
}

#[test]
fn slices_belt_two_slot_distinct_objects_with_outer_and_inner_brim() {
    let input = with_settings(
        DISTINCT_TWO_SLOTS,
        &[
            ("wall_generator", json!("classic")),
            ("brim_type", json!("outer_and_inner")),
            ("brim_width", json!("4")),
        ],
    );
    compare_project_with_native("belt-two-slot-distinct-outer-inner-brim", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "; brim_type = outer_and_inner")
        );
        assert!(native.contains(";TYPE:Brim"));
    });
}

#[test]
fn slices_belt_two_slot_separate_parts_by_object_brim_and_support() {
    let by_object = [
        ("wall_generator", json!("classic")),
        ("print_sequence", json!("by object")),
        ("brim_type", json!("no_brim")),
    ];
    let outer_brim = [
        ("wall_generator", json!("classic")),
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
    ];
    let normal_support = [
        ("wall_generator", json!("classic")),
        ("enable_support", json!("1")),
        ("support_type", json!("normal(auto)")),
        ("support_style", json!("grid")),
    ];
    compare_project_with_native(
        "belt-two-slot-parts-by-object",
        with_settings(TWO_SLOTS_SEPARATE_PARTS, &by_object),
        |native| {
            assert!(
                native
                    .lines()
                    .any(|line| line == "; print_sequence = by object")
            );
            assert!(native.lines().any(|line| line.starts_with("T1")));
        },
    );
    compare_project_with_native(
        "belt-two-slot-parts-brim",
        with_settings(TWO_SLOTS_SEPARATE_PARTS, &outer_brim),
        |native| {
            assert!(native.contains(";TYPE:Brim"));
            assert!(native.lines().any(|line| line.starts_with("T1")));
        },
    );
    compare_project_with_native(
        "belt-two-slot-parts-support",
        with_settings(TWO_SLOTS_SEPARATE_PARTS, &normal_support),
        |native| {
            assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
            assert!(native.lines().any(|line| line.starts_with("T1")));
        },
    );
}

#[test]
fn slices_belt_support_enforcer_with_outer_brim() {
    let input = with_settings(
        ENFORCER_TWO_SLOTS,
        &[
            ("wall_generator", json!("classic")),
            ("brim_type", json!("outer_only")),
            ("brim_width", json!("4")),
        ],
    );
    compare_project_with_native("belt-enforcer-outer-brim", input, |native| {
        assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
        assert!(native.contains(";TYPE:Brim"));
    });
}
