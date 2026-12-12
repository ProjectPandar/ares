use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// A support enforcer volume on a two-part object (an "Add Support
/// Enforcer" state: `src/slic3r/GUI/GUI_Factories.cpp:375`; the writer
/// emits the volume type, `bbs_3mf.cpp:8343-8344`).
#[test]
fn unsliced_saved_support_enforcer_volume_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonordinary-enforcer"),
        "nonordinary-enforcer",
        "tests/parity/saved-nonordinary-volumes/enforcer.3mf",
    );
}

/// A support blocker volume on a two-part object (an "Add Support
/// Blocker" state: `GUI_Factories.cpp:374`).
#[test]
fn unsliced_saved_support_blocker_volume_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonordinary-blocker"),
        "nonordinary-blocker",
        "tests/parity/saved-nonordinary-volumes/blocker.3mf",
    );
}

/// A modifier volume on a two-part object (an "Add Modifier" state:
/// `GUI_Factories.cpp:373`).
#[test]
fn unsliced_saved_modifier_volume_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonordinary-modifier"),
        "nonordinary-modifier",
        "tests/parity/saved-nonordinary-volumes/modifier.3mf",
    );
}

/// A negative volume on a two-part object (an "Add Negative Part" state:
/// `GUI_Factories.cpp:372`).
#[test]
fn unsliced_saved_negative_volume_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonordinary-negative"),
        "nonordinary-negative",
        "tests/parity/saved-nonordinary-volumes/negative.3mf",
    );
}

/// A cloned object (two objects sharing one mesh,
/// `src/slic3r/GUI/Selection.cpp:3322`) whose clone also carries a
/// support enforcer volume: the writer still reuses the owner's
/// resource for the clone's ordinary part (`bbs_3mf.cpp:7371-7392`).
#[test]
fn unsliced_saved_shared_mesh_support_enforcer_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonordinary-mixed"),
        "nonordinary-mixed",
        "tests/parity/saved-nonordinary-volumes/mixed.3mf",
    );
}
