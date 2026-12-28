//! Slicedata load warning and partial-cache parity (`Print.cpp:3383-3414,6948-7118`).
#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::Value;

use crate::runner::{OrcaRunner, repo_root};

use super::super::super::cli_top_level_slice_actions::X1C;
use super::super::{
    case_root, compare_result, export_cache_files, export_cache_named, files, modified, normalized,
    repaired, run_bin, save_project,
};
use super::{combined, write_cache_bytes};

const DIAG_ARGS: [&str; 11] = [
    "--debug",
    "2",
    "--logfile",
    "slice.log",
    "--load-slicedata",
    "cache",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "saved.3mf",
];

fn plain_slice(cwd: &Path, saved: &[u8]) -> String {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), saved).unwrap();
    let plain = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        cwd,
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
    );
    assert!(
        plain.status.success(),
        "plain Ares failed: {}",
        combined(&plain)
    );
    normalized(&fs::read(cwd.join("out/plate_1.gcode")).unwrap(), "Ares")
}

fn run_headless(bin: &Path, cwd: &Path, args: &[&str]) -> std::process::Output {
    crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(cwd)
            .env("NO_AT_BRIDGE", "1")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args),
    )
}

fn run_pair(case: &Path, runner: &OrcaRunner, saved: &[u8], payloads: &[(&str, &[u8])]) -> String {
    for side in ["native", "ares"] {
        let cwd = case.join(side);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), saved).unwrap();
        for (name, bytes) in payloads {
            write_cache_bytes(&cwd, name, bytes);
        }
    }
    let native = run_headless(runner.bin(), &case.join("native"), &DIAG_ARGS);
    let ares = run_headless(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case.join("ares"),
        &DIAG_ARGS,
    );
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native: {}",
        combined(&native)
    );
    assert_eq!(ares.status.code(), Some(0), "Ares: {}", combined(&ares));
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(files(&case.join("ares")), files(&case.join("native")));
    let native_gcode = normalized(
        &fs::read(case.join("native/out/plate_1.gcode")).unwrap(),
        "OrcaSlicer",
    );
    let ares_gcode = normalized(
        &fs::read(case.join("ares/out/plate_1.gcode")).unwrap(),
        "Ares",
    );
    assert_eq!(ares_gcode, native_gcode, "gcode differs at {case:?}");
    let mut report = Vec::new();
    compare_result(&mut report, case);
    assert!(report.is_empty(), "result.json differs: {report:?}");
    ares_gcode
}

#[test]
fn slicedata_load_bad_payload_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("bad-payload-warnings");
    let saved = fs::read(repo_root().join(X1C)).unwrap();
    let plain = plain_slice(&root.join("plain"), &saved);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let cases: [(&str, &[u8]); 3] = [
        ("array-form", &raw),
        ("non-json", b"not json at all"),
        ("json-non-object", b"[1, 2, 3]"),
    ];
    for (label, bytes) in cases {
        let case = root.join(label);
        let gcode = run_pair(&case, &runner, &saved, &[(&name, bytes)]);
        assert_eq!(gcode, plain, "{label} should fall back to normal slicing");
        for side in ["native", "ares"] {
            let log = fs::read_to_string(case.join(side).join("slice.log")).unwrap();
            for line in [
                "plate 1: load Slicing data error, ret=-57",
                "plate 1: switch normal slicing",
            ] {
                assert!(
                    log.contains(line),
                    "{label} {side} log missing {line:?}: {log}"
                );
            }
        }
    }
}

#[test]
fn slicedata_load_missing_object_in_plate_dir_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("missing-object-warning");
    let saved = save_project(
        &runner,
        &root,
        "tests/parity/saved-affine-instances/rotated-duplicate.3mf",
    );
    let plain = plain_slice(&root.join("plain"), &saved);
    let cache_files = export_cache_files(&runner, &root, &saved);
    assert_eq!(cache_files.len(), 2);
    let (kept_name, kept_raw) = &cache_files[1];
    let mutated = modified(kept_raw, |value| {
        let layers = value["layers"].as_array_mut().unwrap();
        assert!(layers.len() > 3);
        layers.truncate(layers.len() - 2);
    });
    let partial = root.join("partial");
    let gcode = run_pair(&partial, &runner, &saved, &[(kept_name, &mutated)]);
    assert_ne!(gcode, plain, "present object's mutated cache must be used");
    for side in ["native", "ares"] {
        let log = fs::read_to_string(partial.join(side).join("slice.log")).unwrap();
        assert!(
            !log.contains("load Slicing data error"),
            "{side} should not log plate error: {log}"
        );
        assert!(
            log.contains(
                "Also can not find the shared object, identify_id 14, maybe shared object is skipped"
            ),
            "{side} missing shared-object warning: {log}"
        );
    }

    let shared_root = case_root("shared-no-warning");
    let shared_saved = save_project(
        &runner,
        &shared_root,
        "tests/parity/shared-mesh-centering/explicit-shared.3mf",
    );
    let (shared_name, shared_raw) = export_cache_named(&runner, &shared_root, &shared_saved);
    let shared_bytes = serde_json::to_vec(&repaired(&shared_raw)).unwrap();
    let shared_case = shared_root.join("loaded");
    run_pair(
        &shared_case,
        &runner,
        &shared_saved,
        &[(&shared_name, &shared_bytes)],
    );
    for side in ["native", "ares"] {
        let log = fs::read_to_string(shared_case.join(side).join("slice.log")).unwrap();
        assert!(
            !log.contains("Also can not find the shared object"),
            "{side} logged unexpected warning for shared twin: {log}"
        );
    }
}

#[test]
fn slicedata_load_zero_layers_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("zero-layers-warning");
    let saved = fs::read(repo_root().join(X1C)).unwrap();
    let plain = plain_slice(&root.join("plain"), &saved);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let zero = modified(&raw, |value| {
        value["layers"] = Value::Array(Vec::new());
    });
    let case = root.join("zero");
    let gcode = run_pair(&case, &runner, &saved, &[(&name, &zero)]);
    assert_eq!(gcode, plain, "zero-layer object must reslice normally");
    for side in ["native", "ares"] {
        let log = fs::read_to_string(case.join(side).join("slice.log")).unwrap();
        assert!(
            !log.contains("load Slicing data error"),
            "{side} should not log plate error: {log}"
        );
        assert!(
            log.contains(
                "Also can not find the shared object, identify_id 22, maybe shared object is skipped"
            ),
            "{side} missing shared-object warning for zero-layer payload: {log}"
        );
    }
}
