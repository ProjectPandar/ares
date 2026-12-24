#![cfg(target_os = "linux")]
//! `Thumbnails.cpp:546-594` stream prefix and preset thumbnail error order.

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
        .prefix(&format!("thumb-edge-{label}-"))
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

fn compare_engine(root: &PathBuf, argv: &[OsString], label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = run(runner.bin(), root, "native", argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{label} {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(root), root, "ares", argv);
    assert_eq!(ares, native, "{label} {root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("result.json"))
            .or_else(|_| fs::read(cwd.join("out/result.json")))
            .unwrap_or_default();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        let contents: Vec<_> = files
            .iter()
            .filter(|name| !name.ends_with('/') && !name.ends_with(".3mf"))
            .map(|name| {
                let bytes = if name.ends_with(".gcode") {
                    gcode(&cwd)
                } else {
                    fs::read(cwd.join(name)).unwrap()
                };
                let bytes = if name == "result.json" || name == "out/result.json" {
                    result_comparison_bytes(&bytes)
                } else {
                    bytes
                };
                (name.clone(), bytes)
            })
            .collect();
        (files, contents, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{label} {root:?}");
}

#[test]
fn semicolon_thumbnail_tail_reads_the_stream_prefix() {
    for (label, action) in [
        ("slice", vec!["--slice", "0", "--outputdir", "out"]),
        ("settings", vec!["--export-settings", "out/settings.json"]),
        ("3mf", vec!["--export-3mf", "out/model.3mf"]),
    ] {
        let (root, file) = project(label, "48x48;300x300");
        let mut argv: Vec<OsString> = action.iter().map(OsString::from).collect();
        argv.push(file.into_os_string());
        compare_engine(&root, &argv, label);
        if label == "slice" {
            let gcode_text = String::from_utf8(gcode(&root.join("native/cwd"))).unwrap();
            assert!(
                gcode_text.contains("; thumbnails = 48x48/PNG"),
                "{gcode_text}"
            );
        }
        if label == "settings" {
            let settings = fs::read_to_string(root.join("native/cwd/out/settings.json")).unwrap();
            assert!(
                settings.contains("\"thumbnails\": \"48x48/PNG\""),
                "{settings}"
            );
        }
        if label == "3mf" {
            assert_eq!(
                super::export_3mf::archive_members(&root.join("ares/cwd/out/model.3mf")),
                super::export_3mf::archive_members(&root.join("native/cwd/out/model.3mf")),
                "{root:?}"
            );
        }
    }
}

#[test]
fn trailing_comma_thumbnail_uses_native_list_text() {
    let (root, file) = project("comma", "48x48,");
    let argv: Vec<OsString> = ["--slice", "0", "--outputdir", "out", file.to_str().unwrap()]
        .into_iter()
        .map(OsString::from)
        .collect();
    compare_engine(&root, &argv, "comma");
    let gcode_text = String::from_utf8(gcode(&root.join("native/cwd"))).unwrap();
    assert!(
        gcode_text
            .lines()
            .any(|line| line == "; thumbnails = 48x48/PNG"),
        "{gcode_text}"
    );
}

#[test]
fn system_preset_thumbnail_error_precedes_resolution() {
    for (index, thumbnails) in ["bad", "0x48", "XYZ", "99999x1", " 48x48/png "]
        .into_iter()
        .enumerate()
    {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let root = tempfile::Builder::new()
            .prefix(&format!("thumb-edge-system-{index}-"))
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
                "from": "system",
                "name": "Missing system machine",
                "inherits": "",
                "version": "2.5.0.0",
                "thumbnails": thumbnails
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
        assert_eq!(native.status.code(), Some(251), "{thumbnails:?} {root:?}");
        assert!(native.stderr.is_empty(), "{thumbnails:?} {root:?}");
        let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
        assert_eq!(ares, native, "{thumbnails:?} {root:?}");
        let observe = |engine: &str| {
            let cwd = root.join(engine).join("cwd");
            let report = fs::read(cwd.join("result.json"))
                .or_else(|_| fs::read(cwd.join("out/result.json")))
                .unwrap_or_default();
            let mut files = inventory(&cwd);
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(
            observe("ares"),
            observe("native"),
            "{thumbnails:?} {root:?}"
        );
    }
}
