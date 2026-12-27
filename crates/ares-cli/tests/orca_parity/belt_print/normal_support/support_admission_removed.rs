use super::{Axis, fixture_on};
use crate::object_emission_cases::belt_print::{self, rewrite_project};

const IR3: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const IR3_2SLOT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);
const IR3_2P_2SLOT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-two-placements-default-support-two-slots.3mf"
);
const ACROSS_STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/across-stock.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/organic-cantilever.3mf");
const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const MESH: &str = "3D/Objects/cube10.stl_1.model";

#[test]
fn two_placement_tree_organic_matches_native() {
    compare_tree_style("belt-two-placement-tree-organic", IR3_2P_2SLOT, "organic");
}

#[test]
fn two_placement_tree_hybrid_matches_native() {
    compare_tree_style(
        "belt-two-placement-tree-hybrid",
        IR3_2P_2SLOT,
        "tree_hybrid",
    );
}

#[test]
fn two_placement_tree_slim_matches_native() {
    compare_tree_style("belt-two-placement-tree-slim", IR3_2P_2SLOT, "tree_slim");
}

#[test]
fn two_placement_tree_manual_matches_native() {
    belt_print::compare_project_with_native(
        "belt-two-placement-tree-manual",
        edit(
            ACROSS_STOCK,
            &[
                ("enable_support", "1"),
                ("support_type", "tree(manual)"),
                ("support_style", "tree_slim"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn single_placement_tree_manual_organic_matches_native() {
    belt_print::compare_project_with_native(
        "belt-single-tree-manual-organic",
        edit(
            CANTILEVER,
            &[
                ("support_type", "tree(manual)"),
                ("support_style", "organic"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn normal_auto_organic_style_matches_native() {
    belt_print::compare_project_with_native(
        "belt-normal-auto-organic",
        edit(
            IR3,
            &[
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "organic"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn normal_manual_organic_style_matches_native() {
    belt_print::compare_project_with_native(
        "belt-normal-manual-organic",
        edit(
            IR3,
            &[
                ("enable_support", "1"),
                ("support_type", "normal(manual)"),
                ("support_style", "organic"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn two_slot_tree_organic_single_placement_matches_native() {
    compare_tree_style("belt-two-slot-tree-organic", IR3_2SLOT, "organic");
}

#[test]
fn tilted_support_brim_enforced_layers_match_native() {
    belt_print::compare_project_with_native(
        "belt-support-brim-enforced",
        edit(
            IR3,
            &[
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "grid"),
                ("brim_type", "outer_only"),
                ("brim_width", "4"),
                ("enforce_support_layers", "2"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn tilted_support_brim_purge_enabled_matches_native() {
    belt_print::compare_project_with_native(
        "belt-support-brim-purge",
        edit(
            IR3,
            &[
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "grid"),
                ("brim_type", "outer_only"),
                ("brim_width", "4"),
                ("enable_belt_purge_tower", "1"),
            ],
        ),
        |_| {},
    );
}

#[test]
fn painted_support_state_three_matches_native() {
    let input = rewrite_project(IR3, |member, bytes| match member {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            config.insert("enable_support".into(), serde_json::json!("1"));
            config.insert("support_type".into(), serde_json::json!("normal(auto)"));
            config.insert("support_style".into(), serde_json::json!("grid"));
            serde_json::to_vec(&config).unwrap()
        }
        MESH => {
            let xml = String::from_utf8(bytes).unwrap();
            let triangle = r#"<triangle v1="0" v2="2" v3="1"/>"#;
            assert_eq!(xml.matches(triangle).count(), 1);
            xml.replacen(
                triangle,
                r#"<triangle paint_supports="0C" v1="0" v2="2" v3="1"/>"#,
                1,
            )
            .into_bytes()
        }
        _ => bytes,
    });
    belt_print::compare_project_with_native("belt-painted-support-state-three", input, |_| {});
}

#[test]
fn two_placement_support_brim_mixed_matches_native() {
    let input = fixture_on(
        ACROSS,
        Axis::X,
        "0",
        &[("brim_type", "outer_only"), ("brim_width", "4")],
    );
    belt_print::compare_project_with_native("belt-two-placement-support-brim", input, |_| {});
}

fn compare_tree_style(name: &str, fixture: &[u8], style: &str) {
    belt_print::compare_project_with_native(
        name,
        edit(
            fixture,
            &[
                ("enable_support", "1"),
                ("support_type", "tree(auto)"),
                ("support_style", style),
                ("support_on_build_plate_only", "0"),
            ],
        ),
        |_| {},
    );
}

fn edit(fixture: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    rewrite_project(fixture, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        for (key, value) in edits {
            config.insert((*key).to_owned(), serde_json::json!(value));
        }
        serde_json::to_vec(&config).unwrap()
    })
}
