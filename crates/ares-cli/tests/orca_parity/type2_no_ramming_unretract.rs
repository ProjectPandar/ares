//! Type 2 tool changes without ramming do not unretract on arrival (v2.5.5 6b94c488).
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const SOURCE: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn project(ramming: bool) -> Vec<u8> {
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
                ("wipe_tower_type", serde_json::json!("type2")),
                ("wipe_tower_wall_type", serde_json::json!("rectangle")),
                ("single_extruder_multi_material", serde_json::json!("0")),
                (
                    "enable_filament_ramming",
                    serde_json::json!(ramming.to_string()),
                ),
                ("filament_multitool_ramming", serde_json::json!(["0", "0"])),
                ("tool_change_on_wipe_tower", serde_json::json!("1")),
                ("prime_tower_skip_points", serde_json::json!("0")),
                ("change_filament_gcode", serde_json::json!("G1 X0 F1200\n")),
                ("enable_prime_tower", serde_json::json!("1")),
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

fn toolchange_blocks(gcode: &str) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<String>> = None;
    for line in gcode.lines() {
        if line == "; CP TOOLCHANGE START" {
            current = Some(Vec::new());
        } else if line == "; CP TOOLCHANGE END" {
            if let Some(block) = current.take() {
                blocks.push(block);
            }
        } else if let Some(block) = current.as_mut()
            && line.starts_with("G1 ")
            && line.contains(" E")
        {
            let tokens = line
                .split(';')
                .next()
                .unwrap()
                .split_whitespace()
                .filter(|word| !word.starts_with('Z') && !word.starts_with('F'))
                .collect::<Vec<_>>();
            block.push(tokens.join(" "));
        }
    }
    blocks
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
fn type2_no_ramming_change_skips_unretract_on_arrival() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for ramming in [false, true] {
        let root = tempfile::Builder::new()
            .prefix(&format!("type2-noram-{ramming}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("in.3mf");
        fs::write(&input, project(ramming)).unwrap();
        let native = run(runner.bin(), &root.join("native"), &input);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &input,
        );
        assert_eq!(
            toolchange_blocks(&ares),
            toolchange_blocks(&native),
            "ramming={ramming} {root:?}"
        );
    }
}
