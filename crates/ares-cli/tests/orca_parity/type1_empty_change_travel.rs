//! A Type 1 tower with an empty change G-code travels to the wipe start (v2.5.5 b8b5b1cc).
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
                ("change_filament_gcode", serde_json::json!("")),
                ("enable_arc_fitting", serde_json::json!("0")),
                ("timelapse_type", serde_json::json!("0")),
                ("enable_wrapping_detection", serde_json::json!("0")),
                ("raft_layers", serde_json::json!("0")),
            ] {
                settings[key] = value;
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn toolchange_travel(gcode: &str) -> Vec<String> {
    let mut moves = Vec::new();
    let mut after_end = false;
    for line in gcode.lines() {
        if line.starts_with("; filament end gcode") {
            after_end = true;
            moves.push("END".to_owned());
            continue;
        }
        if after_end && line.starts_with("; CP_TOOLCHANGE_WIPE") {
            after_end = false;
            moves.push("WIPE".to_owned());
            continue;
        }
        if after_end
            && line.starts_with("G1 ")
            && !line.contains(" E")
            && (line.contains(" X") || line.contains(" Y"))
        {
            let tokens = line
                .split(';')
                .next()
                .unwrap()
                .split_whitespace()
                .filter(|word| !word.starts_with('Z') && !word.starts_with('F'))
                .collect::<Vec<_>>();
            moves.push(tokens.join(" "));
        }
    }
    moves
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
fn empty_change_filament_gcode_still_travels_to_type1_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for skip in [true, false] {
        let root = tempfile::Builder::new()
            .prefix(&format!("type1-empty-change-{skip}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("in.3mf");
        fs::write(&input, project(skip)).unwrap();
        let native = run(runner.bin(), &root.join("native"), &input);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &input,
        );
        assert_eq!(
            toolchange_travel(&ares),
            toolchange_travel(&native),
            "skip={skip} {root:?}"
        );
    }
}
