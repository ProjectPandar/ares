use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// One object with two parts over one shared mesh under a
/// non-uniformly scaled instance (`1 0 0 0 0.1 0 0 0 0.4` build matrix,
/// determinant 0.04): multi-volume objects are never folded
/// (`bbs_3mf.cpp:2341`), so the component transforms — including the
/// second part's 0.5 X scale — are written back verbatim
/// (`bbs_3mf.cpp:7555`), with the scaled source matrices restored into
/// `matrix` (`bbs_3mf.cpp:8362-8375`).
#[test]
fn unsliced_saved_multivolume_scaled_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("multivolume-scaled-instance"),
        "multivolume-scaled-instance",
        "tests/parity/coints-comma-regression/seam-variant.3mf",
    );
}

/// The same two-part scaled shape under different project settings
/// (`0.125` source-matrix scale on the second part): component and
/// matrix metadata round-trip verbatim (`bbs_3mf.cpp:7555`,
/// `:8362-8375`).
#[test]
fn unsliced_saved_multivolume_scaled_instance_alt_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("multivolume-scaled-instance-alt"),
        "multivolume-scaled-instance-alt",
        "tests/parity/front-edge-numeric-cursor/control.3mf",
    );
}

/// The same two-part scaled shape in a third project (`0.125` source
/// scale, spiral-mode settings): the scaled build matrix and both
/// component matrices survive the unsliced round-trip
/// (`bbs_3mf.cpp:7420-7426`, `:7555`).
#[test]
fn unsliced_saved_multivolume_scaled_instance_spiral_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("multivolume-scaled-instance-spiral"),
        "multivolume-scaled-instance-spiral",
        "tests/parity/spiral-lift-printable-area/front-edge-eager-arc-0.3mf",
    );
}
