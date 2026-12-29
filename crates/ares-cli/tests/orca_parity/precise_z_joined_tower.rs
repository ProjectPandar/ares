//! Precise-Z sliver layers join the prime tower layer below (v2.5.5 135f383e).
use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const SOURCE: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn project() -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in [
                ("precise_z_height", serde_json::json!("1")),
                ("min_layer_height", serde_json::json!("0.07")),
                ("wipe_tower_type", serde_json::json!("type2")),
                ("wipe_tower_x", serde_json::json!(["150"])),
                ("wipe_tower_y", serde_json::json!(["150"])),
                ("enable_prime_tower", serde_json::json!("1")),
                ("enable_arc_fitting", serde_json::json!("0")),
                ("timelapse_type", serde_json::json!("0")),
                ("enable_wrapping_detection", serde_json::json!("0")),
                ("raft_layers", serde_json::json!("0")),
            ] {
                settings[key] = value;
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        } else if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 128 134 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 2 80 120 10\"",
                )
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 128 122 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 1.0004 110 120 5.002\"",
                )
                .into_bytes();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn tower_z(gcode: &str) -> BTreeSet<i64> {
    let mut in_tower = false;
    let mut z = 0.0_f64;
    let mut out = BTreeSet::new();
    for line in gcode.lines() {
        if let Some(role) = line
            .strip_prefix(";TYPE:")
            .or_else(|| line.strip_prefix("; FEATURE: "))
        {
            in_tower = role.trim() == "Prime tower";
            continue;
        }
        if !line.starts_with("G1 ") {
            continue;
        }
        let mut extruding = false;
        for word in line.split_whitespace().skip(1) {
            if let Some(value) = word.strip_prefix('Z').and_then(|v| v.parse::<f64>().ok()) {
                z = value;
            } else if let Some(value) = word.strip_prefix('E').and_then(|v| v.parse::<f64>().ok()) {
                extruding = value > 0.0;
            }
        }
        if in_tower && extruding && (line.contains(" X") || line.contains(" Y")) {
            out.insert((z * 1000.0).round() as i64);
        }
    }
    out
}

fn object_z(gcode: &str) -> BTreeSet<i64> {
    let mut in_tower = false;
    let mut z = 0.0_f64;
    let mut out = BTreeSet::new();
    for line in gcode.lines() {
        if let Some(role) = line
            .strip_prefix(";TYPE:")
            .or_else(|| line.strip_prefix("; FEATURE: "))
        {
            in_tower = role.trim() == "Prime tower";
            continue;
        }
        if !line.starts_with("G1 ") {
            continue;
        }
        let mut extruding = false;
        for word in line.split_whitespace().skip(1) {
            if let Some(value) = word.strip_prefix('Z').and_then(|v| v.parse::<f64>().ok()) {
                z = value;
            } else if let Some(value) = word.strip_prefix('E').and_then(|v| v.parse::<f64>().ok()) {
                extruding = value > 0.0;
            }
        }
        if !in_tower && extruding && (line.contains(" X") || line.contains(" Y")) {
            out.insert((z * 1000.0).round() as i64);
        }
    }
    out
}

fn run(bin: &Path, root: &Path, input: &Path) -> String {
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .args(["--outputdir", "out", "--slice", "1"])
        .arg(input)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(cwd.join("out/plate_1.gcode")).unwrap()
}

#[test]
fn precise_z_sliver_layers_join_tower_layer_below() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("precise-z-joined-tower-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("in.3mf");
    fs::write(&input, project()).unwrap();
    let native = run(runner.bin(), &root.join("native"), &input);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        &input,
    );
    let native_tower = tower_z(&native);
    let native_object = object_z(&native);
    assert_eq!(tower_z(&ares), native_tower, "{root:?}");
    assert!(!native_tower.is_empty(), "{root:?}");
    let sliver_joined = native_object
        .iter()
        .zip(native_object.iter().skip(1))
        .any(|(lower, upper)| upper - lower < 70 && !native_tower.contains(upper));
    assert!(
        sliver_joined,
        "no joined sliver layer in Native output {root:?}"
    );
}
