use std::path::Path;

use super::saved_multi_object::{check, check_export, native_generated_input};
use crate::OrcaRunner;

#[path = "saved_zero_instance.rs"]
mod saved_zero_instance;

fn check_auxiliary_source(label: &str, seed: &str, repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner
        .work_dir()
        .join(format!("auxiliary-source-{label}-{repair}"));
    let input = native_generated_input(&runner, &root.join("resave"), seed);
    check_export(&runner, &root, &input, repair);
}

const MODIFIER: &str = "tests/parity/painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf";

#[test]
fn saved_auxiliary_source_modifier_matches_native() {
    check_auxiliary_source("modifier", MODIFIER, false);
}

#[test]
fn saved_auxiliary_source_modifier_with_repair_matches_native() {
    check_auxiliary_source("modifier", MODIFIER, true);
}

const NEGATIVE: &str = "tests/parity/painted-fuzzy/stock-fuzzy-painted-negative-volume.3mf";

#[test]
fn saved_auxiliary_source_negative_matches_native() {
    check_auxiliary_source("negative", NEGATIVE, false);
}

#[test]
fn saved_auxiliary_source_negative_with_repair_matches_native() {
    check_auxiliary_source("negative", NEGATIVE, true);
}

const BLOCKER: &str = "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-volume-blocker.3mf";

#[test]
fn saved_auxiliary_source_blocker_matches_native() {
    check_auxiliary_source("blocker", BLOCKER, false);
}

#[test]
fn saved_auxiliary_source_blocker_with_repair_matches_native() {
    check_auxiliary_source("blocker", BLOCKER, true);
}

const ENFORCER: &str = "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-volume-enforcer.3mf";

#[test]
fn saved_auxiliary_source_enforcer_matches_native() {
    check_auxiliary_source("enforcer", ENFORCER, false);
}

#[test]
fn saved_auxiliary_source_enforcer_with_repair_matches_native() {
    check_auxiliary_source("enforcer", ENFORCER, true);
}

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

#[path = "scene_modifier_paint.rs"]
mod scene_modifier_paint;

#[path = "scene_layer_ranges_brim_ears.rs"]
mod scene_layer_ranges_brim_ears;

#[path = "scene_cut_families.rs"]
mod scene_cut_families;
