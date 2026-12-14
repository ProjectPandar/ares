use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

const ROTATED90_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/cubic-trapezoidal/c1.3mf");

/// One instance rotated 90 degrees about Z (`2.22044605e-16 1 0 -1 ...`
/// build matrix) over a single centred volume whose component carries it
/// 2 mm in Z: the importer folds the volume offset into the instance
/// offset and zeroes the volume offset (`bbs_3mf.cpp:2337-2358`), and the
/// writer emits the folded build matrix (`bbs_3mf.cpp:7420-7426`).
#[test]
fn unsliced_saved_single_volume_rotated90_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("single-volume-rotated90"),
        ROTATED90_SEED,
    );
}

const ROTATED31_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/ironing-layer-direction/aligned.3mf");

/// One instance rotated about Z by the `0.857167300702 0.51503807491`
/// build matrix over a single volume: the same single-volume fold
/// (`bbs_3mf.cpp:2337-2358`) with a general rotation part.
#[test]
fn unsliced_saved_single_volume_rotated31_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("single-volume-rotated31"),
        ROTATED31_SEED,
    );
}

const SCALED_SHARED_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-flow-ratio-state/control.3mf");

/// Two objects sharing one mesh, each instance scaled non-uniformly
/// (`0.1 0 0 0 0.1 0 0 0 5` build matrices, determinant 0.05): the fold
/// transfers each shared volume offset through its instance linear part
/// (`bbs_3mf.cpp:2337-2358`), and the writer emits the scaled matrices
/// (`bbs_3mf.cpp:7420-7426`).
#[test]
fn unsliced_saved_single_volume_scaled_shared_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("single-volume-scaled-shared"),
        SCALED_SHARED_SEED,
    );
}

/// Two objects in large negative build coordinates, one rotated 45
/// degrees about Z (`0.707106781` build matrix) and one translated: each
/// single volume folds its own offset (`bbs_3mf.cpp:2337-2358`) and both
/// build items are written back (`bbs_3mf.cpp:7854-7885`).
#[test]
fn unsliced_saved_single_volume_rotated45_two_objects_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner
            .work_dir()
            .join("single-volume-rotated45-two-objects"),
        "single-volume-rotated45-two-objects",
        "tests/parity/sequential-origin-writer-frame/p1s-byobject.3mf",
    );
}

/// Three single-volume objects, the middle instance rotated 90 degrees
/// and the other two translated: the fold applies per object
/// (`bbs_3mf.cpp:2337-2358`), so the translated instances keep their
/// offsets while the rotated one absorbs its volume offset.
#[test]
fn unsliced_saved_single_volume_mixed_instances_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("single-volume-mixed-instances"),
        "single-volume-mixed-instances",
        "tests/parity/arachne/default-prisms.3mf",
    );
}

const HOLED_ROTATED_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/internal-bridge-output/triangles-count1.3mf");

/// One holed prism rotated 90 degrees about Z over a single volume whose
/// component carries it 2 mm in Z: the fold moves that offset into the
/// build matrix (`bbs_3mf.cpp:2337-2358`, `:7420-7426`).
#[test]
fn unsliced_saved_single_volume_holed_rotated_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("single-volume-holed-rotated"),
        HOLED_ROTATED_SEED,
    );
}
