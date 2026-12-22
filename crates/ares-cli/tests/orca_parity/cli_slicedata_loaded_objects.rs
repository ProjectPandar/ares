//! Multi-object swept slicedata load parity cases.
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use crate::runner::OrcaRunner;

use super::super::{
    case_root, compare_result, export_cache_files, export_cache_named, files, normalized, repaired,
    run_bin, save_project,
};
use super::{combined, write_cache_bytes, write_case};

#[test]
fn slicedata_load_multi_object_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("multi-object");
    let saved = save_project(&runner, &root, "tests/parity/arachne/default-prisms.3mf");
    let cache_files = export_cache_files(&runner, &root, &saved);
    assert!(
        cache_files.len() > 1,
        "fixture must export several object caches"
    );
    let case_root = root.join("loaded");
    for side in ["native", "ares"] {
        let cwd = case_root.join(side);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
        for (name, raw) in &cache_files {
            write_cache_bytes(&cwd, name, &serde_json::to_vec(&repaired(raw)).unwrap());
        }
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
    let native = run_bin(runner.bin(), &case_root.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &args,
    );
    let mut report = Vec::new();
    if native.status.code() != Some(0) || ares.status.code() != Some(0) {
        report.push(format!(
            "rc native={:?} ares={:?}: native={} ares={}",
            native.status.code(),
            ares.status.code(),
            combined(&native),
            combined(&ares)
        ));
    }
    if files(&case_root.join("ares")) != files(&case_root.join("native")) {
        report.push("output inventory differs".to_owned());
    }
    if let (Ok(native_bytes), Ok(ares_bytes)) = (
        fs::read(case_root.join("native/out/plate_1.gcode")),
        fs::read(case_root.join("ares/out/plate_1.gcode")),
    ) {
        if normalized(&ares_bytes, "Ares") != normalized(&native_bytes, "OrcaSlicer") {
            report.push("gcode differs from Native loaded output".to_owned());
        }
    } else {
        report.push("missing gcode".to_owned());
    }
    compare_result(&mut report, &case_root);
    assert!(
        report.is_empty(),
        "multi-object loaded cache mismatch: {}",
        report.join(", ")
    );
}

#[test]
fn slicedata_load_multi_object_missing_cache_falls_back_to_slice() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("multi-object-missing");
    let saved = save_project(&runner, &root, "tests/parity/arachne/default-prisms.3mf");
    let cache_files = export_cache_files(&runner, &root, &saved);
    assert!(
        cache_files.len() > 1,
        "fixture must export several object caches"
    );
    let case_root = root.join("loaded");
    for side in ["native", "ares"] {
        let cwd = case_root.join(side);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
        for (name, raw) in cache_files.iter().skip(1) {
            write_cache_bytes(&cwd, name, &serde_json::to_vec(&repaired(raw)).unwrap());
        }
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
    let native = run_bin(runner.bin(), &case_root.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &args,
    );
    assert!(
        native.status.success() && ares.status.success(),
        "missing-object fallback failed: native={} ares={}",
        combined(&native),
        combined(&ares)
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer")
    );
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(
        report.is_empty(),
        "missing-object fallback result mismatch: {}",
        report.join(", ")
    );
}

#[test]
fn slicedata_load_multi_volume_first_layer_groups_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut failures = Vec::new();
    for (label, fixture) in [
        (
            "groups-separated",
            "tests/parity/auto-brim-exact-group-assignment/separated-auto.3mf",
        ),
        (
            "groups-overlap",
            "tests/parity/auto-brim-exact-group-assignment/overlap-auto.3mf",
        ),
    ] {
        let root = case_root(label);
        let saved = save_project(&runner, &root, fixture);
        let (name, raw) = export_cache_named(&runner, &root, &saved);
        let payload = repaired(&raw);
        let case_root = root.join("loaded");
        for side in ["native", "ares"] {
            write_case(&case_root.join(side), &saved, &name, &payload);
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
        let native = run_bin(runner.bin(), &case_root.join("native"), &args);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &args,
        );
        let mut report = Vec::new();
        if native.status.code() != Some(0) || ares.status.code() != Some(0) {
            report.push(format!(
                "rc native={:?} ares={:?}: native={} ares={}",
                native.status.code(),
                ares.status.code(),
                combined(&native),
                combined(&ares)
            ));
        }
        if files(&case_root.join("ares")) != files(&case_root.join("native")) {
            report.push("output inventory differs".to_owned());
        }
        let (Ok(native_bytes), Ok(ares_bytes)) = (
            fs::read(case_root.join("native/out/plate_1.gcode")),
            fs::read(case_root.join("ares/out/plate_1.gcode")),
        ) else {
            report.push("missing gcode".to_owned());
            failures.push(format!("{label}: {}", report.join(", ")));
            continue;
        };
        if normalized(&ares_bytes, "Ares") != normalized(&native_bytes, "OrcaSlicer") {
            report.push("gcode differs from Native loaded output".to_owned());
        }
        compare_result(&mut report, &case_root);
        if !report.is_empty() {
            failures.push(format!("{label}: {}", report.join(", ")));
        }
    }
    assert!(
        failures.is_empty(),
        "loaded multi-volume first-layer group mismatches:\n{}",
        failures.join("\n")
    );
}
