//! Type 1 tower travel starts from the tracked head position (v2.5.5 ae457191).
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const SOURCE: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn project(skip_points: bool) -> Vec<u8> {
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
                ("wipe_tower_type", serde_json::json!("type1")),
                ("wipe_tower_wall_type", serde_json::json!("rectangle")),
                ("prime_tower_width", serde_json::json!("40")),
                ("prime_tower_brim_width", serde_json::json!("3")),
                ("prime_volume", serde_json::json!("45")),
                ("prime_tower_skip_points", serde_json::json!(skip_points)),
                ("wipe_tower_x", serde_json::json!(["80"])),
                ("wipe_tower_y", serde_json::json!(["60"])),
                (
                    "change_filament_gcode",
                    serde_json::json!("G1 Y190 F18000\n"),
                ),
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
                .replace("1 128 134 5", "1 87 105 5")
                .replace("1 128 122 5", "1 87 125 5")
                .into_bytes();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn first_move_after_change(gcode: &str) -> (f64, f64) {
    let mut seen = false;
    for line in gcode.lines() {
        if line == "G1 Y190 F18000" {
            seen = true;
            continue;
        }
        if !seen || !(line.starts_with("G1 ") || line.starts_with("G0 ")) {
            continue;
        }
        let mut x = None;
        let mut y = None;
        for word in line.split_whitespace().skip(1) {
            if let Some(value) = word.strip_prefix('X').and_then(|v| v.parse().ok()) {
                x = Some(value);
            }
            if let Some(value) = word.strip_prefix('Y').and_then(|v| v.parse().ok()) {
                y = Some(value);
            }
        }
        if let (Some(x), Some(y)) = (x, y) {
            return (x, y);
        }
    }
    panic!("no move after change_gcode");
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
fn type1_tower_travel_keeps_untouched_axis() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for skip in [true, false] {
        let root = tempfile::Builder::new()
            .prefix(&format!("type1-change-travel-{skip}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("in.3mf");
        fs::write(&input, project(skip)).unwrap();
        let native = first_move_after_change(&run(runner.bin(), &root.join("native"), &input));
        let ares = first_move_after_change(&run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &input,
        ));
        assert!(
            (native.0 - ares.0).abs() < 0.1 && (native.1 - ares.1).abs() < 0.1,
            "skip={skip} native={native:?} ares={ares:?} {root:?}"
        );
        if skip {
            assert!(native.1 > 60.0, "route starts above tower {root:?}");
        }
    }
}
