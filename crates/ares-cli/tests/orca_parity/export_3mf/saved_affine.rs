use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

const ROTATED_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-affine-instances/rotated.3mf");

/// One instance rotated 45 degrees about Z (an Object Manipulation
/// rotation state: `change_rotation_value`,
/// `src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:351`, applied by
/// `Selection::rotate`, `src/slic3r/GUI/Selection.cpp:1343`; the writer
/// emits the full matrix, `bbs_3mf.cpp:7422-7426`).
#[test]
fn unsliced_saved_rotated_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("rotated"),
        "rotated",
        "tests/parity/saved-affine-instances/rotated.3mf",
    );
}

#[test]
fn unsliced_saved_rotated_instance_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("rotated-seed"),
        ROTATED_SEED,
    );
}

const SCALED_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-affine-instances/scaled.3mf");

/// One instance uniformly scaled to 150% (an Object Manipulation scale
/// state: `change_scale_value`,
/// `src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:408`, applied by
/// `Selection::scale`, `src/slic3r/GUI/Selection.cpp:1475`). The scaled
/// 10 mm cube spans Z -7.5..7.5, so on-bed placement writes offset Z 7.5
/// (`ModelObject::ensure_on_bed`, `src/libslic3r/Model.cpp:1896`).
#[test]
fn unsliced_saved_scaled_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("scaled"),
        "scaled",
        "tests/parity/saved-affine-instances/scaled.3mf",
    );
}

#[test]
fn unsliced_saved_scaled_instance_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(&runner, &runner.work_dir().join("scaled-seed"), SCALED_SEED);
}

const ROTATED_DUPLICATE_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-affine-instances/rotated-duplicate.3mf");

/// A second instance rotated 30 degrees about Z (a duplicated instance
/// carries rotation and scaling, `Plater::increase_instances`,
/// `src/slic3r/GUI/Plater.cpp:19298` at `:19315`; one build item and one
/// plate record per instance, `bbs_3mf.cpp:7422-7426`, `:8575-8605`).
#[test]
fn unsliced_saved_rotated_duplicate_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("rotated-duplicate"),
        "rotated-duplicate",
        "tests/parity/saved-affine-instances/rotated-duplicate.3mf",
    );
}

#[test]
fn unsliced_saved_rotated_duplicate_instance_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("rotated-duplicate-seed"),
        ROTATED_DUPLICATE_SEED,
    );
}

const SCALED_DUPLICATE_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-affine-instances/scaled-duplicate.3mf");

/// A second instance uniformly scaled to 150% at on-bed Z 7.5 (see the
/// single scaled instance above).
#[test]
fn unsliced_saved_scaled_duplicate_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("scaled-duplicate"),
        "scaled-duplicate",
        "tests/parity/saved-affine-instances/scaled-duplicate.3mf",
    );
}

#[test]
fn unsliced_saved_scaled_duplicate_instance_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("scaled-duplicate-seed"),
        SCALED_DUPLICATE_SEED,
    );
}
