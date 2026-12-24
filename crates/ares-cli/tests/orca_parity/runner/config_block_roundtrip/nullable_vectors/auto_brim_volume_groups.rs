//! `PrintObjectSlice.cpp:557-577,580-663`: automatic brim groups follow volume
//! intersections on every layer, not only on the first layer.

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

use super::mixed_nozzle_diameter::input::{Shape, project};

fn auto_brim(update: Value) -> Value {
    let mut base = json!({
        "brim_type": "auto_brim",
        "brim_width": "5",
        "enable_prime_tower": "0",
        "enable_support": "0",
        "initial_layer_line_width": "0.62",
        "nozzle_diameter": ["0.4", "0.4"],
        "raft_layers": "0",
        "skirt_loops": "0",
    });
    base.as_object_mut()
        .unwrap()
        .extend(update.as_object().unwrap().clone());
    base
}

fn compare(name: &str, project: &[u8], brim: bool) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, &format!("auto-brim-groups-{name}-"));
    assert_eq!(
        case.native.contains("; FEATURE: Brim\n"),
        brim,
        "Native brim presence: {:?}",
        case.root
    );
    case.compare(ares_core::GenerationMetadata::default());
}

#[test]
fn touching_parts_use_one_auto_brim_volume_group() {
    let project = project(Shape::Touching, 0.5, auto_brim(json!({})));
    compare("touching", &project, false);
}

#[test]
fn touching_parts_use_one_volume_group_with_different_nozzles() {
    let update = auto_brim(json!({
        "nozzle_diameter": ["0.4", "0.6"],
        "filament_map": ["1", "2", "1", "1"],
    }));
    let project = project(Shape::Touching, 0.5, update);
    compare("touching-different-nozzles", &project, false);
}

#[test]
fn by_object_touching_parts_use_one_auto_brim_volume_group() {
    let update = auto_brim(json!({"print_sequence": "by object"}));
    let project = project(Shape::Touching, 0.5, update);
    compare("touching-by-object", &project, false);
}

#[test]
fn outer_only_brim_keeps_both_touching_parts() {
    let update = auto_brim(json!({"brim_type": "outer_only"}));
    let project = project(Shape::Touching, 0.5, update);
    compare("outer-only", &project, true);
}

#[test]
fn separate_parts_keep_their_auto_brim() {
    let project = project(Shape::Separate, 0.5, auto_brim(json!({})));
    compare("separate", &project, true);
}

#[test]
fn raft_suppresses_the_auto_brim() {
    let update = auto_brim(json!({"raft_layers": "1"}));
    let project = project(Shape::Touching, 0.5, update);
    compare("raft", &project, false);
}

#[test]
fn first_layer_corner_gap_merges_the_volume_group() {
    let update = auto_brim(json!({"elefant_foot_compensation": "0"}));
    let project = project(Shape::GapFirst, 0.5, update);
    compare("gap-first", &project, false);
}

#[test]
fn upper_layer_corner_gap_merges_the_volume_group() {
    let update = auto_brim(json!({"elefant_foot_compensation": "0"}));
    let project = project(Shape::GapUpper, 0.5, update);
    compare("gap-upper", &project, false);
}

#[test]
fn part_inside_hole_keeps_the_brim_clear_of_the_ring() {
    let update = auto_brim(json!({"elefant_foot_compensation": "0"}));
    let project = project(Shape::Hole, 0.5, update);
    compare("hole", &project, true);
}

#[test]
fn negative_cylinder_auto_brim_matches_native() {
    let update = auto_brim(json!({
        "elefant_foot_compensation": "0",
        "extruder_nozzle_stats": ["Standard#1", "Standard#1"],
        "inner_wall_line_width": "110%",
        "outer_wall_line_width": "105%",
        "resolution": "0.1",
    }));
    let project = project(Shape::NegativeCylinder, 0.5, update);
    compare("negative-auto", &project, true);
}

#[test]
fn negative_cylinder_outer_brim_matches_native() {
    let update = auto_brim(json!({
        "brim_type": "outer_only",
        "elefant_foot_compensation": "0",
        "extruder_nozzle_stats": ["Standard#1", "Standard#1"],
        "inner_wall_line_width": "110%",
        "outer_wall_line_width": "105%",
        "resolution": "0.1",
    }));
    let project = project(Shape::NegativeCylinder, 0.5, update);
    compare("negative-outer", &project, true);
}
