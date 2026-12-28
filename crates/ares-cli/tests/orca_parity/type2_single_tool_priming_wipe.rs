//! One primed Type 2 tool wipes with volume 0 (v2.5.5 888e3151).
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const SOURCE: &[u8] = include_bytes!("../../../../tests/parity/template-rng/flashforge-04.3mf");

fn project(diagonal: &str) -> Vec<u8> {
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
                ("timelapse_type", serde_json::json!("1")),
                ("enable_prime_tower", serde_json::json!("1")),
                ("wipe_tower_type", serde_json::json!("type2")),
                ("single_extruder_multi_material", serde_json::json!("1")),
                (
                    "single_extruder_multi_material_priming",
                    serde_json::json!("1"),
                ),
                ("wipe_tower_x", serde_json::json!(["100"])),
                ("wipe_tower_y", serde_json::json!(["100"])),
                ("flush_volumes_matrix", serde_json::json!([diagonal])),
                ("filament_colour", serde_json::json!(["#F2754E"])),
                ("nozzle_diameter", serde_json::json!(["0.4"])),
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

fn priming(gcode: &str) -> Vec<&str> {
    let mut lines = gcode.lines();
    lines
        .find(|line| *line == "; CP PRIMING START")
        .expect("priming start");
    let mut block = Vec::new();
    for line in lines.by_ref() {
        if line == "; CP PRIMING END" {
            break;
        }
        if line.starts_with("G1 ") {
            block.push(line);
        }
    }
    block
}

fn run(bin: &Path, root: &Path, input: &Path) -> String {
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .args(["--outputdir", "out", "--slice", "0"])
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
fn single_primed_tool_wipes_with_zero_volume() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for diagonal in ["77", "0"] {
        let root = tempfile::Builder::new()
            .prefix(&format!("type2-single-prime-{diagonal}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("in.3mf");
        fs::write(&input, project(diagonal)).unwrap();
        let native = run(runner.bin(), &root.join("native"), &input);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &input,
        );
        assert_eq!(
            priming(&ares),
            priming(&native),
            "diagonal={diagonal} {root:?}"
        );
    }
}
