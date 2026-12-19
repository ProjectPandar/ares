//! Loaded slicedata parity for self-exported normal and tree support caches.
#![cfg(target_os = "linux")]

use std::fs;

use crate::runner::OrcaRunner;

use super::super::{
    case_root, compare_result, export_cache_named, files, normalized, repaired, run_bin,
    save_project,
};
use super::{combined, with_settings, write_case};

fn reload_support_cache(
    fixture: &str,
    edits: &[(&str, &str)],
    expected_support_type: i64,
    label: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root(label);
    let saved = save_project(&runner, &root, fixture);
    let saved = if edits.is_empty() {
        saved
    } else {
        with_settings(&saved, edits)
    };
    let (name, raw) = export_cache_named(&runner, &root.join("export"), &saved);
    let payload = repaired(&raw);
    let support_layers = payload["support_layers"].as_array().unwrap();
    assert!(
        !support_layers.is_empty(),
        "{label}: Native exported no support layers"
    );
    assert!(
        support_layers
            .iter()
            .all(|layer| layer["support_type"].as_i64() == Some(expected_support_type)),
        "{label}: expected support_type {expected_support_type}"
    );
    assert!(
        support_layers
            .iter()
            .any(|layer| !layer["support_fills"]["entities"]
                .as_array()
                .unwrap()
                .is_empty()),
        "{label}: Native exported no support fills"
    );

    let reload = root.join("reload");
    for side in ["native", "ares"] {
        write_case(&reload.join(side), &saved, &name, &payload);
    }
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &reload.join("native"), &args);
    assert!(
        native.status.success(),
        "{label}: Native reload failed: {}",
        combined(&native)
    );
    let ares = run_bin(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &reload.join("ares"),
        &args,
    );
    assert!(
        ares.status.success(),
        "{label}: Ares reload failed: {}",
        combined(&ares)
    );
    assert_eq!(files(&reload.join("ares")), files(&reload.join("native")));
    let native_bytes = fs::read(reload.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(reload.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer"),
        "{label}: reloaded G-code differs"
    );
    let mut report = Vec::new();
    compare_result(&mut report, &reload);
    assert!(
        report.is_empty(),
        "{label}: result.json mismatch: {report:?}"
    );
}

#[test]
fn slicedata_load_normal_support_cache_matches_native() {
    reload_support_cache(
        "tests/parity/support-continuity/floating-indep0.3mf",
        &[],
        0,
        "normal-support",
    );
}

#[test]
fn slicedata_load_tree_support_cache_matches_native() {
    reload_support_cache(
        "tests/parity/mk4-tree-support-default-short-edge/default.3mf",
        &[("support_style", "tree_slim")],
        1,
        "tree-support",
    );
}
