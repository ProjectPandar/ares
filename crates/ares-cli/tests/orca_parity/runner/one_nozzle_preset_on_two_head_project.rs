//! One-nozzle preset loaded over a two-head project (`OrcaSlicer.cpp:6974-6980`,
//! `ToolOrdering.cpp:1614-1618,1770-1880`, `PrintConfig.cpp:14193,14230`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::{OrcaRunner, repo_root};
use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
};

const PROJECT: &str = "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf";
const PRESETS: &str = "tests/parity/direct-stl-process-compatibility";
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL: &str = "Metadata/model_settings.config";

fn fixture(relative: &str) -> Vec<u8> {
    fs::read(repo_root().join(relative)).unwrap()
}

fn project(mode: Option<&str>, single_nozzle: bool) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(fixture(PROJECT))).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        if member.is_dir() {
            output.add_directory(member.name(), options).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == SETTINGS {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            if let Some(mode) = mode {
                value["filament_map_mode"] = json!(mode);
            }
            if single_nozzle {
                value["extruder_max_nozzle_count"] = json!(["1"]);
            }
            bytes = serde_json::to_vec(&value).unwrap();
        } else if member.name() == MODEL
            && let Some(mode) = mode
        {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replace(
                    "key=\"filament_map_mode\" value=\"Manual\"",
                    &format!("key=\"filament_map_mode\" value=\"{mode}\""),
                )
                .into_bytes();
        }
        output.start_file(member.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn compare_case(label: &str, project: &[u8], slice: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("one-nozzle-two-head-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv = [
        "--slice",
        slice,
        "--outputdir",
        "out",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
        "input.3mf",
    ];
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), project).unwrap();
        for name in ["machine.json", "process.json", "filament.json"] {
            fs::write(cwd.join(name), fixture(&format!("{PRESETS}/{name}"))).unwrap();
        }
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let context = format!("{label} slice {slice}; {root:?}");
    assert_eq!(codes[1], codes[0], "exit code mismatch: {context}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel} mismatch: {context}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory mismatch: {context}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "00000.log mismatch: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json mismatch: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native_gcode), Some(ares_gcode)) => {
            compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
                .unwrap_or_else(|error| panic!("gcode mismatch: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}

#[test]
fn manual_slice_1_matches_native() {
    compare_case("manual-slice1", &project(None, false), "1");
}

#[test]
fn manual_slice_0_matches_native() {
    compare_case("manual-slice0", &project(None, false), "0");
}

#[test]
fn auto_for_flush_slice_1_matches_native() {
    compare_case(
        "auto-for-flush-slice1",
        &project(Some("Auto For Flush"), false),
        "1",
    );
}

#[test]
fn auto_for_flush_slice_0_matches_native() {
    compare_case(
        "auto-for-flush-slice0",
        &project(Some("Auto For Flush"), false),
        "0",
    );
}

#[test]
fn auto_for_match_slice_1_matches_native() {
    compare_case(
        "auto-for-match-slice1",
        &project(Some("Auto For Match"), false),
        "1",
    );
}

#[test]
fn auto_for_match_slice_0_matches_native() {
    compare_case(
        "auto-for-match-slice0",
        &project(Some("Auto For Match"), false),
        "0",
    );
}

#[test]
fn single_max_nozzle_manual_slice_1_matches_native() {
    compare_case("single-max-nozzle-manual-slice1", &project(None, true), "1");
}

#[test]
fn single_max_nozzle_manual_slice_0_matches_native() {
    compare_case("single-max-nozzle-manual-slice0", &project(None, true), "0");
}

#[test]
fn single_max_nozzle_auto_reports_master_refusal() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for mode in ["Auto For Flush", "Auto For Match"] {
        let root = tempfile::Builder::new()
            .prefix("single-max-nozzle-auto-refusal-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let cwd = root.join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), project(Some(mode), true)).unwrap();
        for name in ["machine.json", "process.json", "filament.json"] {
            fs::write(cwd.join(name), fixture(&format!("{PRESETS}/{name}"))).unwrap();
        }
        let code = invoke_cli(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &cwd,
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "input.3mf",
            ],
        );
        let context = format!("{mode}; {root:?}");
        assert_eq!(code, Some(156), "{context}");
        assert_eq!(
            fs::read(root.join("stdout.log")).unwrap(),
            b"run found error, return -100, exit...\n",
            "{context}"
        );
        assert_eq!(
            fs::read(root.join("stderr.log")).unwrap(),
            b"master_extruder_id out of range\n",
            "{context}"
        );
        assert!(
            fs::read_to_string(cwd.join("00000.log"))
                .unwrap()
                .ends_with("found slicing or export error for partplate 1\n"),
            "{context}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], -100, "{context}");
        assert_eq!(report["plate_index"], 1, "{context}");
        assert!(!cwd.join("out/plate_1.gcode").exists(), "{context}");
    }
}
