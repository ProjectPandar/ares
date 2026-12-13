use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// One object whose mesh carries two support-painted facets
/// (`paint_supports="4"`, the enforcer encoding packed by
/// `Model.cpp:4123`): the importer recreates `supported_facets`
/// (`bbs_3mf.cpp:4040,5378-5401`) and the unsliced writer emits the codes
/// back (`bbs_3mf.cpp:7763-7771`).
#[test]
fn unsliced_saved_supports_painted_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-painted-organic"),
        "supports-painted-organic",
        "crates/ares-cli/tests/organic_merge_affinity/overhang-organic.3mf",
    );
}

/// One honeycomb object with two support-painted facets
/// (`paint_supports="4"`): the same round-trip on a second saved project
/// shape (`bbs_3mf.cpp:7763-7771`).
#[test]
fn unsliced_saved_supports_painted_honeycomb_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-painted-honeycomb"),
        "supports-painted-honeycomb",
        "tests/defined-behavior/support-ironing/three-d-honeycomb.3mf",
    );
}

/// One object painted for both supports and fuzzy skin
/// (`paint_supports="8"` blocker encoding with `paint_fuzzy_skin="4"`):
/// both annotations round-trip on the unsliced route
/// (`bbs_3mf.cpp:7763-7798`).
#[test]
fn unsliced_saved_supports_and_fuzzy_painted_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-fuzzy-painted-blocker"),
        "supports-fuzzy-painted-blocker",
        "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-painted-blocker.3mf",
    );
}

/// One object painted with enforcer supports and fuzzy skin
/// (`paint_supports="4"` with `paint_fuzzy_skin="4"`): the enforcer
/// encoding round-trips beside the fuzzy painting
/// (`bbs_3mf.cpp:7763-7798`).
#[test]
fn unsliced_saved_supports_and_fuzzy_enforcer_painted_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-fuzzy-painted-enforcer"),
        "supports-fuzzy-painted-enforcer",
        "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-painted-enforcer.3mf",
    );
}

/// Two objects sharing one centred mesh shape, one carrying
/// twenty-four blocker-painted facets (`paint_supports="8"`): differing
/// facet annotations keep separate resources (`bbs_3mf.cpp:7371-7396`)
/// and each mesh emits its own painting (`bbs_3mf.cpp:7763-7771`).
#[test]
fn unsliced_saved_supports_painted_two_objects_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-painted-two-objects"),
        "supports-painted-two-objects",
        "tests/parity/shared-mesh-centering/facet-isolation.3mf",
    );
}

/// One object in a raft-offset project with two support-painted facets
/// (`paint_supports="4"`): the painting round-trips beside the project
/// raft settings (`bbs_3mf.cpp:7763-7771`).
#[test]
fn unsliced_saved_supports_painted_raft_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("supports-painted-raft"),
        "supports-painted-raft",
        "tests/parity/support-ironing-raft-offset/raft-two-layers.3mf",
    );
}
