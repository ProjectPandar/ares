//! Unmarked 3MF projects under `--uptodate` refresh `print_compatible_printers`
//! (`OrcaSlicer.cpp:3344-3367`) and `filament_self_index` (`OrcaSlicer.cpp:3510-3548,3836-3846`)
//! before `FullPrintConfig` default completion and variant expansion
//! (`OrcaSlicer.cpp:4250-4259`, `PrintConfig.cpp:11402-11428`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    case_support::invoke_cli,
    runner::{OrcaRunner, join_paths, repo_root},
};

const PE_SOURCE: &str = "bbl-layer-object-labels/non-bbl.3mf";
const PS_SOURCE: &str = "interface-shells/two-region-prism.3mf";
const PRESETS_DIR: &str = "direct-stl-process-compatibility";

#[test]
fn unmarked_embedded_config_export_settings_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("unmarked-uptodate-export-settings");
    for (label, source) in [("pe", PE_SOURCE), ("ps", PS_SOURCE)] {
        let input = write_unmarked_3mf(&root.join(format!("{label}.3mf")), source, false);
        let args = [
            "--debug",
            "0",
            "--outputdir",
            "out",
            "--export-settings",
            "out/o.json",
            "--uptodate",
            input.to_str().unwrap(),
        ];
        let (native, ares) = run_both(&runner, &root.join(label), &args);
        let native_cfg = read_json(&native.join("out/o.json"));
        let ares_cfg = read_json(&ares.join("out/o.json"));
        assert_eq!(native_cfg["filament_self_index"], json!(["1", "1"]));
        assert_eq!(native_cfg["activate_air_filtration"], json!(["0", "0"]));
        assert_eq!(
            native_cfg["complete_print_exhaust_fan_speed"],
            json!(["80", "80"])
        );
        assert_eq!(native_cfg["print_compatible_printers"], json!([]));
        assert_eq!(ares_cfg, native_cfg, "{label} --export-settings --uptodate");
    }
}

#[test]
fn unmarked_embedded_config_slice_all_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("unmarked-uptodate-slice-all");
    for (label, source) in [("pe", PE_SOURCE), ("ps", PS_SOURCE)] {
        let input = write_unmarked_3mf(&root.join(format!("{label}.3mf")), source, false);
        let args = [
            "--debug",
            "0",
            "--outputdir",
            "out",
            "--slice",
            "0",
            "--uptodate",
            input.to_str().unwrap(),
        ];
        let (native, ares) = run_both(&runner, &root.join(label), &args);
        let native_gcode = normalized_gcode(&native.join("out/plate_1.gcode"));
        let ares_gcode = normalized_gcode(&ares.join("out/plate_1.gcode"));
        assert!(native_gcode.contains("\n; filament_self_index = 1,1\n"));
        assert!(native_gcode.contains("\n; activate_air_filtration = 0,0\n"));
        assert!(native_gcode.contains("\n; print_compatible_printers = \n"));
        assert_eq!(ares_gcode, native_gcode, "{label} --slice 0 --uptodate");
    }
}

#[test]
fn unmarked_embedded_config_load_settings_export_settings_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("unmarked-uptodate-load-settings");
    let input = write_unmarked_3mf(&root.join("pe.3mf"), PE_SOURCE, false);
    let presets = repo_root().join("tests/parity").join(PRESETS_DIR);
    let settings = join_paths([presets.join("machine.json"), presets.join("process.json")].iter());
    let args = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        settings.as_str(),
        "--export-settings",
        "out/o.json",
        "--uptodate",
        input.to_str().unwrap(),
    ];
    let (native, ares) = run_both(&runner, &root.join("pe"), &args);
    let native_cfg = read_json(&native.join("out/o.json"));
    let ares_cfg = read_json(&ares.join("out/o.json"));
    assert_eq!(native_cfg["filament_self_index"], json!(["1", "1"]));
    assert_eq!(native_cfg["activate_air_filtration"], json!(["0", "0"]));
    assert_eq!(
        ares_cfg, native_cfg,
        "pe --load-settings --export-settings --uptodate"
    );
}

#[test]
fn unmarked_embedded_config_export_3mf_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("unmarked-uptodate-export-3mf");
    let input = write_unmarked_3mf(&root.join("pe.3mf"), PE_SOURCE, false);
    let args = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
        "--uptodate",
        input.to_str().unwrap(),
    ];
    let (native, ares) = run_both(&runner, &root.join("pe"), &args);
    let native_cfg = read_archive_settings(&native.join("out/e.3mf"));
    let ares_cfg = read_archive_settings(&ares.join("out/e.3mf"));
    assert_eq!(native_cfg["filament_self_index"], json!(["1", "1"]));
    assert_eq!(native_cfg["activate_air_filtration"], json!(["0", "0"]));
    assert_eq!(native_cfg["print_compatible_printers"], json!([]));
    assert_eq!(ares_cfg, native_cfg, "pe --export-3mf --uptodate");
}

#[test]
fn bare_unmarked_3mf_export_settings_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bare-unmarked-uptodate-export");
    let input = write_unmarked_3mf(&root.join("bare.3mf"), PE_SOURCE, true);
    let args = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-settings",
        "out/o.json",
        "--uptodate",
        input.to_str().unwrap(),
    ];
    let (native, ares) = run_both(&runner, &root.join("bare"), &args);
    let native_cfg = read_json(&native.join("out/o.json"));
    let ares_cfg = read_json(&ares.join("out/o.json"));
    assert_eq!(native_cfg["filament_self_index"], json!([]));
    assert_eq!(native_cfg["activate_air_filtration"], json!(["0"]));
    assert_eq!(native_cfg["print_compatible_printers"], json!([]));
    assert_eq!(ares_cfg, native_cfg, "bare --export-settings --uptodate");
}

fn run_both(runner: &OrcaRunner, dir: &Path, args: &[&str]) -> (PathBuf, PathBuf) {
    let native = dir.join("native/cwd");
    let ares = dir.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        assert_eq!(invoke_cli(bin, cwd, args), Some(0), "{cwd:?}");
    }
    (native, ares)
}

fn write_unmarked_3mf(dest: &Path, fixture: &str, drop_metadata: bool) -> PathBuf {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let source = repo_root().join("tests/parity").join(fixture);
    let mut reader = ZipArchive::new(fs::File::open(source).unwrap()).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(dest).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if drop_metadata && name.starts_with("Metadata/") {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let xml = String::from_utf8(bytes).unwrap();
            let stripped = strip_producer_metadata(&xml);
            bytes = stripped.into_bytes();
        }
        writer.start_file(&name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    dest.to_path_buf()
}

fn strip_producer_metadata(xml: &str) -> String {
    let mut result = xml.to_owned();
    for attr in ["name=\"Application\"", "name=\"OrcaSlicer\""] {
        while let Some(attr_pos) = result.find(attr) {
            let start = result[..attr_pos].rfind("<metadata").unwrap();
            let end = result[attr_pos..].find("</metadata>").unwrap() + attr_pos + 11;
            result.replace_range(start..end, "");
        }
    }
    result
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn read_archive_settings(path: &Path) -> Value {
    let mut zip = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    zip.by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn normalized_gcode(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.contains("generated by ") && !line.starts_with("; filament_dev_"))
        .collect::<Vec<_>>()
        .join("\n")
}
