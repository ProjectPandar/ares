//! Precise Seam warning parity: combined text, modifier naming/order,
//! `--pipe` warning records, result.json, exit code and unchanged G-code.

#[path = "precise_seam_warnings/fixtures.rs"]
mod fixtures;
#[path = "precise_seam_warnings/support.rs"]
mod support;

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::OrcaRunner;
use crate::artifacts;
use fixtures::{WarningKind, warning_project};
use support::{
    assert_ordered_subset, compare_single_plate, compare_single_plate_project,
    compare_two_plates_project, inventory, normalized_gcode, normalized_report, run,
    warning_records,
};

#[test]
fn precise_seam_no_effect_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-no-effect-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::NoEffect, false);
}

#[test]
fn precise_seam_full_containment_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-full-contain-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::FullContain, false);
}

#[test]
fn precise_seam_multiple_intersections_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-multiple-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::Multiple, false);
}

#[test]
fn precise_seam_weak_blocked_full_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-weak-blocked-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::WeakBlockedFull, false);
}

#[test]
fn precise_seam_two_reasons_combine_in_order_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-two-reasons-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::TwoReasons, false);
}

#[test]
fn precise_seam_same_reason_on_two_objects_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-same-reason-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::SameReasonTwoObjects, false);
}

#[test]
fn precise_seam_strict_single_plate_keeps_warning_out_of_report_and_exit() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-strict-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_single_plate(&runner, &root, WarningKind::NoEffect, true);
}

#[test]
fn precise_seam_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for name in [
        "center",
        "enforced",
        "blocked",
        "neutral",
        "painted-blocked",
    ] {
        let root = tempfile::Builder::new()
            .prefix(&format!("precise-seam-control-{name}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let project = root.join("project.3mf");
        fs::write(&project, fixtures::tracked_control(name)).unwrap();
        let native = run(
            runner.bin(),
            &root.join("native"),
            &project,
            &["--slice", "1", "--outputdir", "out"],
            (true, 0),
        );
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &project,
            &["--slice", "1", "--outputdir", "out"],
            (true, 0),
        );
        let native_cwd = root.join("native");
        let ares_cwd = root.join("ares");
        let native_out = native_cwd.join("out");
        let ares_out = ares_cwd.join("out");
        assert_eq!(
            inventory(&ares_out),
            ["plate_1.gcode", "result.json"],
            "{name}"
        );
        let native_report = normalized_report(&native_out);
        let ares_report = normalized_report(&ares_out);
        assert_eq!(ares_report, native_report, "{name}");
        assert_eq!(
            ares_report["sliced_plates"][0]["warning_message"], "",
            "{name}"
        );
        assert_eq!(ares_report["warnings"], json!([]), "{name}");
        assert_eq!(
            normalized_gcode(&ares_out.join("plate_1.gcode")),
            normalized_gcode(&native_out.join("plate_1.gcode")),
            "{name}"
        );
        assert_eq!(warning_records(&ares), Vec::<&Value>::new(), "{name}");
        assert_ordered_subset(&native, &ares, &root);
    }
}

#[test]
fn precise_seam_two_plates_slice_zero_carries_warning_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-two-plates-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("project.3mf");
    fs::write(&project, warning_project(WarningKind::FullContain)).unwrap();
    compare_two_plates_project(&runner, &root, &project, false);
}

#[test]
fn precise_seam_two_plates_strict_rejects_on_next_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-seam-two-plates-strict-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("project.3mf");
    fs::write(&project, warning_project(WarningKind::FullContain)).unwrap();
    compare_two_plates_project(&runner, &root, &project, true);
}

#[test]
fn precise_seam_spiral_vase_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, kind) in [
        ("no-effect", WarningKind::NoEffect),
        ("full-contain", WarningKind::FullContain),
        ("weak-blocked", WarningKind::WeakBlockedFull),
    ] {
        let single = tempfile::Builder::new()
            .prefix(&format!("precise-seam-spiral-single-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        compare_single_plate_project(&runner, &single, &fixtures::spiral_project(kind), false);
        let two = tempfile::Builder::new()
            .prefix(&format!("precise-seam-spiral-two-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let project = two.join("project.3mf");
        fs::write(&project, fixtures::spiral_project(kind)).unwrap();
        compare_two_plates_project(&runner, &two, &project, false);
    }
}
