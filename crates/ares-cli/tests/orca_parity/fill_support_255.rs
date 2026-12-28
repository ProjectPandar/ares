//! v2.5.5 ports for fill, bridges and support behavior.

use crate::OrcaRunner;
use crate::runner::{native_api_cli::NativeCase, repo_root};

fn compare_fixture(runner: &OrcaRunner, fixture: &str, label: &str) {
    let project = std::fs::read(repo_root().join(fixture)).unwrap();
    let case = NativeCase::slice(runner, &project, label);
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 29, 0, 0, 0,
    ));
}

#[test]
fn grid_support_column_keeps_lines_below_other_support() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/support-grid-column-alignment/witness.3mf",
        "grid-support-column-",
    );
}

#[test]
fn combine_infill_with_raft_first_object_layer() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/combine-infill-raft/witness.3mf",
        "combine-infill-raft-",
    );
}

#[test]
fn hybrid_tree_first_layer_expansion_stays_on_bed() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/tree-hybrid-bed-expansion/witness.3mf",
        "tree-hybrid-bed-expansion-",
    );
}

#[test]
fn smoothed_infill_corners_use_five_micron_tolerance_floor() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/infill-corner-tolerance/witness.3mf",
        "infill-corner-tolerance-",
    );
}

#[test]
fn honeycomb_multiline_rejoins_clipped_outlines() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/multiline-infill-joined-outlines/witness.3mf",
        "honeycomb-multiline-outlines-",
    );
}

#[test]
fn extra_bridge_keeps_solid_infill_along_its_edge() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/extra-bridge-solid-edge/witness.3mf",
        "extra-bridge-solid-edge-",
    );
}

#[test]
fn modifier_sparse_infill_flow_ratio_stays_on_its_fill() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/modifier-sparse-flow-ratio/witness.3mf",
        "modifier-sparse-flow-ratio-",
    );
}

#[test]
fn build_plate_only_support_trims_normal_enforcers() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/support-enforcer-buildplate-only/witness.3mf",
        "support-enforcer-buildplate-only-",
    );
}

#[test]
fn organic_tree_support_keeps_first_layer_roof_tips() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/organic-first-layer-roof-tips/witness.3mf",
        "organic-first-layer-roof-tips-",
    );
}

#[test]
fn tree_support_interface_ironing_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/tree-support-interface-ironing/witness.3mf",
        "tree-support-interface-ironing-",
    );
}

#[test]
fn bridge_in_another_filament_anchors_on_neighbours() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_fixture(
        &runner,
        "tests/parity/bridge-neighbour-anchor/witness.3mf",
        "bridge-neighbour-anchor-",
    );
}
