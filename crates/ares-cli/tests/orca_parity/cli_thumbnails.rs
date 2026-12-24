#![cfg(target_os = "linux")]
//! `Config.cpp:1151-1167`, `PrintConfig.cpp:10046-10073`, `OrcaSlicer.cpp:7193`:
//! the CLI slices without a thumbnail callback and keeps the raw string.

use std::{ffi::OsString, fs, path::PathBuf};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
        export_3mf_sliced_rejection::rewrite_project,
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

fn project(label: &str, thumbnails: &str) -> (PathBuf, PathBuf) {
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-thumbnails-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["thumbnails"] = json!(thumbnails);
        serde_json::to_string(&settings).unwrap()
    });
    let file = root.join("project.3mf");
    fs::write(&file, rewritten).unwrap();
    (root, file)
}

fn compare_project(label: &str, thumbnails: &str, expected_raw: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, file) = project(label, thumbnails);
    let argv: Vec<OsString> = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        file.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares, native, "{root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("out/result.json")).unwrap();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        (files, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{root:?}");
    let native_gcode = String::from_utf8(gcode(&root.join("native/cwd"))).unwrap();
    let ares_gcode = String::from_utf8(gcode(&root.join("ares/cwd"))).unwrap();
    assert!(ares_gcode == native_gcode, "G-code differs: {root:?}");
    assert!(
        native_gcode.lines().any(|line| line == expected_raw),
        "Native witness missing {expected_raw:?}: {root:?}"
    );
}

#[test]
fn invalid_embedded_thumbnails_keep_the_raw_string_in_gcode() {
    compare_project(
        "invalid",
        "48x48/PNG,bogus",
        "; thumbnails = 48x48/PNG,bogus",
    );
}

#[test]
fn valid_embedded_thumbnails_are_normalized_in_gcode() {
    compare_project(
        "valid",
        "48x48/PNG,300x300",
        "; thumbnails = 48x48/PNG, 300x300/PNG",
    );
}

#[test]
fn invalid_loaded_machine_preset_is_refused_as_invalid_preset() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-thumbnails-preset-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let machine = root.join("machine.json");
    fs::write(
        &machine,
        json!({
            "nozzle_diameter": ["0.4"],
            "printable_area": ["0x0", "220x0", "220x220", "0x220"],
            "printable_height": "250",
            "printer_model": "Creality Ender-3",
            "printer_variant": "0.4",
            "retraction_length": ["4"],
            "machine_start_gcode": "G28",
            "before_layer_change_gcode": ";BEFORE\n",
            "layer_change_gcode": "",
            "gcode_flavor": "marlin",
            "max_layer_height": ["0.36"],
            "min_layer_height": ["0.08"],
            "type": "machine",
            "from": "User",
            "name": "M",
            "inherits": "",
            "version": "2.5.0.0",
            "thumbnails": "48x48/PNG,bogus"
        })
        .to_string(),
    )
    .unwrap();
    let argv: Vec<OsString> = [
        "--load-settings".into(),
        machine.into_os_string(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        repo_root()
            .join("tests/parity/orca_cli_ender3.3mf")
            .into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(251), "{root:?}");
    assert!(native.stderr.is_empty(), "{root:?}");
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares, native, "{root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("out/result.json")).unwrap();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        (files, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{root:?}");
}
