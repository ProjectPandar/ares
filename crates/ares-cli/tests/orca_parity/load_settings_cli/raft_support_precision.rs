//! Raft support G-code uses standard precision unless support ironing keeps
//! high precision (`GCode.cpp:9036-9040`), for raft-only and raft-with-support,
//! normal and tree, high precision and default, whole-file parity.

use std::{fs, path::Path};

use serde_json::Value;

use crate::{
    artifacts, golden,
    load_settings_cli::banner_normalized,
    runner::{OrcaRunner, repo_root, stages},
};

fn check_raft_support_precision(
    label: &str,
    enable_support: &str,
    support_type: &str,
    high_precision: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("raft-support-precision-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = repo_root().join("tests/parity/raft-support-precision");
    let precision = if high_precision { "1" } else { "0" };
    let mut edited = Vec::new();
    for name in ["machine", "process"] {
        let mut value: Value =
            serde_json::from_slice(&fs::read(presets.join(format!("{name}.json"))).unwrap())
                .unwrap();
        value["high_precision_gcode"] = Value::String(precision.to_owned());
        if name == "process" {
            value["raft_layers"] = Value::String("2".to_owned());
            value["enable_support"] = Value::String(enable_support.to_owned());
            value["support_type"] = Value::String(support_type.to_owned());
        }
        let target = root.join(format!("{name}.json"));
        fs::write(&target, serde_json::to_vec(&value).unwrap()).unwrap();
        edited.push(target);
    }
    let filament = root.join("filament.json");
    fs::copy(presets.join("filament.json"), &filament).unwrap();
    let settings = edited
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    let argv = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        presets.join("V.obj").display().to_string(),
    ];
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
}

#[test]
fn raft_only_high_precision_normal_matches_native() {
    check_raft_support_precision("raft-hp-normal", "0", "normal(auto)", true);
}

#[test]
fn raft_only_default_precision_normal_matches_native() {
    check_raft_support_precision("raft-std-normal", "0", "normal(auto)", false);
}

#[test]
fn raft_only_high_precision_tree_matches_native() {
    check_raft_support_precision("raft-hp-tree", "0", "tree(auto)", true);
}

#[test]
fn raft_only_default_precision_tree_matches_native() {
    check_raft_support_precision("raft-std-tree", "0", "tree(auto)", false);
}

#[test]
fn raft_with_support_high_precision_normal_matches_native() {
    check_raft_support_precision("raft-sup-hp-normal", "1", "normal(auto)", true);
}

#[test]
fn raft_with_support_default_precision_normal_matches_native() {
    check_raft_support_precision("raft-sup-std-normal", "1", "normal(auto)", false);
}

#[test]
fn raft_with_support_high_precision_tree_matches_native() {
    check_raft_support_precision("raft-sup-hp-tree", "1", "tree(auto)", true);
}

#[test]
fn raft_with_support_default_precision_tree_matches_native() {
    check_raft_support_precision("raft-sup-std-tree", "1", "tree(auto)", false);
}
