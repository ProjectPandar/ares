//! `GCode::extrude_support` (`GCode.cpp:9010-9096`): the label of each support
//! path and the small speed of a zero-length path, whole-file.

use std::{fs, path::Path};

use serde_json::Value;

use crate::{
    artifacts, golden,
    load_settings_cli::banner_normalized,
    runner::{OrcaRunner, repo_root, stages},
};

/// Slices with both engines, compares the whole G-code and requires every
/// `expected` text in Native's.
fn compare(label: &str, model: &str, options: &[(&str, &str)], expected: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("support-path-extrusion-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let parity = repo_root().join("tests/parity");
    let presets = parity.join("direct-stl-process-compatibility");
    let mut process: Value =
        serde_json::from_slice(&fs::read(presets.join("process.json")).unwrap()).unwrap();
    for (key, value) in options {
        process[key] = Value::String((*value).to_owned());
    }
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let argv = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &format!(
            "{};{}",
            presets.join("machine.json").display(),
            process_path.display()
        ),
        "--load-filaments",
        presets.join("filament.json").to_str().unwrap(),
        parity.join(model).to_str().unwrap(),
    ]
    .map(str::to_owned)
    .to_vec();
    let [native, ares] = [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(side, bin)| {
        let work = root.join(side);
        fs::create_dir_all(work.join("out")).unwrap();
        stages::run_exact_with_env(bin, argv.clone(), &[], stages::Stage::Slice, &work)
            .unwrap_or_else(|error| panic!("{side} failed at {work:?}: {error}"));
        banner_normalized(&fs::read(work.join("out/plate_1.gcode")).unwrap())
    });
    if let Some(difference) = golden::first_difference(&native, &ares) {
        panic!("{difference}\n{root:?}");
    }
    let native = String::from_utf8(native).unwrap();
    for text in expected {
        assert!(native.contains(text), "Native has no {text:?}: {root:?}");
    }
}

#[test]
fn raft_only_support_ironing_label_matches_native() {
    compare(
        "raft-only",
        "direct-stl-process-compatibility/cube10.stl",
        &[
            ("gcode_comments", "1"),
            ("support_ironing", "1"),
            ("raft_layers", "1"),
        ],
        &[" ; support ironing\n"],
    );
}

#[test]
fn support_and_object_ironing_labels_match_native() {
    compare(
        "support-and-object",
        "raft-support-precision/V.obj",
        &[
            ("gcode_comments", "1"),
            ("support_ironing", "1"),
            ("ironing_type", "top"),
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("raft_layers", "2"),
        ],
        &[
            " ; move to first support ironing point\n",
            " ; support ironing\n",
            " ; move to first ironing point\n",
            " ; ironing\n",
        ],
    );
}

#[test]
fn zero_length_support_path_speed_with_raft_matches_native() {
    compare(
        "zero-length",
        "spiral-vase-narrow-layers/extruder_idler.obj",
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_interface_pattern", "concentric"),
            ("support_interface_top_layers", "2"),
            ("raft_layers", "1"),
        ],
        &[],
    );
}
