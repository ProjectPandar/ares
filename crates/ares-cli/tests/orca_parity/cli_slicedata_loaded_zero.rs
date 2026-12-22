//! Zero-layer loaded cache parity cases.
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::Value;

use crate::runner::OrcaRunner;

use super::super::super::cli_top_level_slice_actions::MK4;
use super::super::{
    case_root, compare_result, export_cache_named, files, modified, normalized, run_bin,
    save_project,
};
use super::{combined, write_case};

#[test]
fn slicedata_load_zero_layer_cache_reslices_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("zero-layer");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let bytes = modified(&raw, |value| {
        assert!(!value["layers"].as_array().unwrap().is_empty());
        value["layers"] = Value::Array(Vec::new());
    });
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    let plain_cwd = root.join("plain");
    fs::create_dir_all(&plain_cwd).unwrap();
    fs::write(plain_cwd.join("saved.3mf"), &saved).unwrap();
    let plain = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &plain_cwd,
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
    let plain_gcode = normalized(
        &fs::read(plain_cwd.join("out/plate_1.gcode")).unwrap(),
        "Ares",
    );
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
    assert!(
        native.status.success() && ares.status.success(),
        "zero-layer load failed: native={} ares={}",
        combined(&native),
        combined(&ares)
    );
    assert_eq!(
        files(&case_root.join("ares")),
        files(&case_root.join("native"))
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    let native_norm = normalized(&native_bytes, "OrcaSlicer");
    let ares_norm = normalized(&ares_bytes, "Ares");
    assert_eq!(ares_norm, native_norm);
    assert_eq!(ares_norm, plain_gcode);
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(report.is_empty(), "zero-layer result mismatch: {report:?}");
}
