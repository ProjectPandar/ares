//! Shared-object cache export and loaded parity cases.
#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Output};

use serde_json::Value;

use crate::runner::OrcaRunner;

use super::super::{
    case_root, compare_result, export_cache_files, files, modified, normalized, repaired, run_bin,
    save_project,
};
use super::{combined, write_cache_bytes, write_case};

const LOAD_ARGS: [&str; 9] = [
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

const PLAIN_ARGS: [&str; 7] = [
    "--debug",
    "0",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "saved.3mf",
];

const EXPORT_ARGS: [&str; 9] = [
    "--debug",
    "0",
    "--export-slicedata",
    "out/cache",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "saved.3mf",
];

fn assert_loaded_parity(case_root: &Path, native: &Output, ares: &Output, label: &str) -> String {
    if !native.status.success() || !ares.status.success() {
        return format!(
            "{label}: rc native={:?} ares={:?}: native={} ares={}",
            native.status.code(),
            ares.status.code(),
            combined(native),
            combined(ares)
        );
    }
    if files(&case_root.join("ares")) != files(&case_root.join("native")) {
        return format!("{label}: output inventory differs");
    }
    let (Ok(native_bytes), Ok(ares_bytes)) = (
        fs::read(case_root.join("native/out/plate_1.gcode")),
        fs::read(case_root.join("ares/out/plate_1.gcode")),
    ) else {
        return format!("{label}: missing gcode");
    };
    if normalized(&ares_bytes, "Ares") != normalized(&native_bytes, "OrcaSlicer") {
        return format!("{label}: gcode differs from Native loaded output");
    }
    let mut report = Vec::new();
    compare_result(&mut report, case_root);
    if report.is_empty() {
        String::new()
    } else {
        format!("{label}: {}", report.join(", "))
    }
}

#[test]
fn slicedata_shared_export_skips_shared_objects_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases: [(&str, &str, &[&str]); 5] = [
        (
            "explicit-shared",
            "tests/parity/shared-mesh-centering/explicit-shared.3mf",
            &["obj_14.json"],
        ),
        (
            "implicit-shared",
            "tests/parity/shared-mesh-centering/implicit-shared.3mf",
            &["obj_14.json"],
        ),
        (
            "copy-far-wide",
            "tests/parity/brim-cross-entry/copy-far-wide.3mf",
            &["obj_14.json"],
        ),
        (
            "rotated-duplicate",
            "tests/parity/saved-affine-instances/rotated-duplicate.3mf",
            &["obj_14.json", "obj_9.json"],
        ),
        (
            // Print.cpp:3427-3436 keeps different layer ranges unshared;
            // Print.cpp:6810-6815 exports one obj cache per non-shared PrintObject.
            "transform-group-ranges",
            "tests/parity/object-layer-profiles/transform-group-ranges.3mf",
            &["obj_14.json", "obj_15.json", "obj_16.json", "obj_17.json"],
        ),
    ];
    let mut failures = Vec::new();
    for (label, fixture, expected) in cases {
        let root = case_root(&format!("shared-export-{label}"));
        let saved = save_project(&runner, &root, fixture);
        let native = export_cache_files(&runner, &root, &saved);
        let names = native
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        if names != expected {
            failures.push(format!(
                "{label}: Native cache file set {names:?} != {expected:?}"
            ));
            continue;
        }
        let ares_cwd = root.join("ares-export");
        fs::create_dir_all(ares_cwd.join("out/cache")).unwrap();
        fs::write(ares_cwd.join("saved.3mf"), &saved).unwrap();
        let output = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &EXPORT_ARGS,
        );
        if !output.status.success() {
            failures.push(format!(
                "{label}: Ares export failed: {}",
                combined(&output)
            ));
            continue;
        }
        let plate = ares_cwd.join("out/cache/1");
        let mut ares = fs::read_dir(&plate)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, fs::read(path).unwrap())
            })
            .collect::<Vec<_>>();
        ares.sort_by(|left, right| left.0.cmp(&right.0));
        if ares != native {
            failures.push(format!(
                "{label}: Ares export differs from Native shared export"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "shared cache export mismatches:\n{}",
        failures.join("\n")
    );
}

#[test]
fn slicedata_loaded_shared_objects_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases = [
        (
            "explicit-shared",
            "tests/parity/shared-mesh-centering/explicit-shared.3mf",
        ),
        (
            "implicit-shared",
            "tests/parity/shared-mesh-centering/implicit-shared.3mf",
        ),
        (
            "copy-far-wide",
            "tests/parity/brim-cross-entry/copy-far-wide.3mf",
        ),
        (
            "rotated-duplicate",
            "tests/parity/saved-affine-instances/rotated-duplicate.3mf",
        ),
        (
            "transform-group-ranges",
            "tests/parity/object-layer-profiles/transform-group-ranges.3mf",
        ),
    ];
    let mut failures = Vec::new();
    for (label, fixture) in cases {
        let root = case_root(&format!("shared-loaded-{label}"));
        let saved = save_project(&runner, &root, fixture);
        let cache_files = export_cache_files(&runner, &root, &saved);
        let case_root = root.join("loaded");
        for side in ["native", "ares"] {
            let cwd = case_root.join(side);
            fs::create_dir_all(&cwd).unwrap();
            fs::write(cwd.join("saved.3mf"), &saved).unwrap();
            for (name, raw) in &cache_files {
                write_cache_bytes(&cwd, name, &serde_json::to_vec(&repaired(raw)).unwrap());
            }
        }
        let native = run_bin(runner.bin(), &case_root.join("native"), &LOAD_ARGS);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &LOAD_ARGS,
        );
        let report = assert_loaded_parity(&case_root, &native, &ares, label);
        if !report.is_empty() {
            failures.push(report);
        }
    }
    assert!(
        failures.is_empty(),
        "loaded shared cache mismatches:\n{}",
        failures.join("\n")
    );
}

#[test]
fn slicedata_loaded_shared_clone_reuses_modified_cache_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases = [
        (
            "explicit-shared",
            "tests/parity/shared-mesh-centering/explicit-shared.3mf",
        ),
        (
            "implicit-shared",
            "tests/parity/shared-mesh-centering/implicit-shared.3mf",
        ),
        (
            "copy-far-wide",
            "tests/parity/brim-cross-entry/copy-far-wide.3mf",
        ),
    ];
    let mut failures = Vec::new();
    for (label, fixture) in cases {
        let root = case_root(&format!("shared-modified-{label}"));
        let saved = save_project(&runner, &root, fixture);
        let cache_files = export_cache_files(&runner, &root, &saved);
        if cache_files.len() != 1 {
            failures.push(format!(
                "{label}: expected one shared cache file, got {}",
                cache_files.len()
            ));
            continue;
        }
        let (name, raw) = &cache_files[0];
        let bytes = modified(raw, |value| {
            let layers = value["layers"].as_array_mut().unwrap();
            assert!(
                layers.len() > 1,
                "{label}: fixture must have several layers"
            );
            layers.pop();
        });
        let payload: Value = serde_json::from_slice(&bytes).unwrap();
        let case_root = root.join("loaded");
        for side in ["native", "ares"] {
            write_case(&case_root.join(side), &saved, name, &payload);
        }
        let native = run_bin(runner.bin(), &case_root.join("native"), &LOAD_ARGS);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &LOAD_ARGS,
        );
        let report = assert_loaded_parity(&case_root, &native, &ares, label);
        if !report.is_empty() {
            failures.push(report);
        }
    }
    assert!(
        failures.is_empty(),
        "shared clone loaded cache reuse mismatches:\n{}",
        failures.join("\n")
    );
}

#[test]
fn slicedata_loaded_shared_missing_cache_falls_back_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut failures = Vec::new();
    let shared_fixture = "tests/parity/shared-mesh-centering/explicit-shared.3mf";
    let root = case_root("shared-missing");
    let saved = save_project(&runner, &root, shared_fixture);
    let plain_cwd = root.join("plain");
    fs::create_dir_all(&plain_cwd).unwrap();
    fs::write(plain_cwd.join("saved.3mf"), &saved).unwrap();
    let plain = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &plain_cwd,
        &PLAIN_ARGS,
    );
    assert!(
        plain.status.success(),
        "plain Ares failed: {}",
        combined(&plain)
    );
    let plain_gcode = normalized(
        &fs::read(plain_cwd.join("out/plate_1.gcode")).unwrap(),
        "Ares",
    );
    let exported = export_cache_files(&runner, &root, &saved);
    assert_eq!(
        exported.len(),
        1,
        "explicit shared fixture exports one cache"
    );
    let (shared_name, _) = &exported[0];
    let variants = [
        ("empty-cache", Vec::new()),
        ("empty-file", vec![(shared_name.clone(), Vec::new())]),
    ];
    for (label, cache_files) in variants {
        let case_root = root.join(label);
        for side in ["native", "ares"] {
            let cwd = case_root.join(side);
            fs::create_dir_all(&cwd).unwrap();
            fs::write(cwd.join("saved.3mf"), &saved).unwrap();
            for (name, raw) in &cache_files {
                write_cache_bytes(&cwd, name, raw);
            }
        }
        let native = run_bin(runner.bin(), &case_root.join("native"), &LOAD_ARGS);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &LOAD_ARGS,
        );
        let report = assert_loaded_parity(&case_root, &native, &ares, label);
        if !report.is_empty() {
            failures.push(report);
            continue;
        }
        let ares_gcode = normalized(
            &fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap(),
            "Ares",
        );
        if ares_gcode != plain_gcode {
            failures.push(format!("{label}: fallback gcode differs from plain slice"));
        }
    }
    let root = case_root("shared-partial-missing");
    let saved = save_project(
        &runner,
        &root,
        "tests/parity/saved-affine-instances/rotated-duplicate.3mf",
    );
    let cache_files = export_cache_files(&runner, &root, &saved);
    assert!(
        cache_files.len() > 1,
        "rotated duplicate must export two caches"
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
    let native = run_bin(runner.bin(), &case_root.join("native"), &LOAD_ARGS);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &LOAD_ARGS,
    );
    let report = assert_loaded_parity(&case_root, &native, &ares, "partial-missing");
    if !report.is_empty() {
        failures.push(report);
    }
    assert!(
        failures.is_empty(),
        "shared missing-cache fallback mismatches:\n{}",
        failures.join("\n")
    );
}
