use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// A precise-seam center volume beside model parts in a multipart
/// object (the seam-painting helper shape; `bbs_3mf.cpp:8345-8347`).
#[test]
fn unsliced_saved_precise_seam_center_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("precise-seam-center"),
        "precise-seam-center",
        "tests/parity/saved-precise-seam-volumes/center.3mf",
    );
}

/// A precise-seam left volume carrying a dormant setting
/// (`bbs_3mf.cpp:8399` stores it as `precise_seam_config:wall_loops`;
/// the loader restores it only for a valid seam on a modifier,
/// `:5467-5478`).
#[test]
fn unsliced_saved_precise_seam_dormant_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("precise-seam-dormant"),
        "precise-seam-dormant",
        "tests/parity/saved-precise-seam-volumes/dormant.3mf",
    );
}

/// An invalid seam value is inert (`bbs_3mf.cpp:5464-5465`): the
/// volume stays a plain modifier and no seam metadata survives.
#[test]
fn unsliced_saved_precise_seam_invalid_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("precise-seam-invalid"),
        "precise-seam-invalid",
        "tests/parity/saved-precise-seam-volumes/invalid.3mf",
    );
}

/// Seam metadata on a non-modifier is inert (`bbs_3mf.cpp:5464`):
/// the volume stays a normal part and no seam metadata survives.
#[test]
fn unsliced_saved_precise_seam_on_normal_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("precise-seam-on-normal"),
        "precise-seam-on-normal",
        "tests/parity/saved-precise-seam-volumes/onnormal.3mf",
    );
}
