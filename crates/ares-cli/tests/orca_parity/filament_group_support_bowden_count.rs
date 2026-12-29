//! Both support-only filaments prefer the Bowden group (v2.5.5 7c74e7d6).
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const GEOMETRY: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf");
const X2D: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);

fn project() -> Vec<u8> {
    let mut x2d = zip::ZipArchive::new(Cursor::new(X2D)).unwrap();
    let mut settings = {
        let mut entry = x2d.by_name("Metadata/project_settings.config").unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    };
    for (key, value) in [
        (
            "filament_colour",
            serde_json::json!(["#EE2222", "#22CC44", "#2233EE"]),
        ),
        ("filament_type", serde_json::json!(["PLA", "PLA", "PLA"])),
        (
            "filament_ids",
            serde_json::json!(["GFA00", "GFA00", "GFA00"]),
        ),
        ("filament_map", serde_json::json!(["1", "1", "1"])),
        ("support_filament", serde_json::json!("2")),
        ("support_interface_filament", serde_json::json!("3")),
        ("enable_support", serde_json::json!("1")),
        ("support_threshold_angle", serde_json::json!("30")),
        ("support_on_build_plate_only", serde_json::json!("0")),
        ("enable_prime_tower", serde_json::json!("0")),
        ("enable_arc_fitting", serde_json::json!("0")),
        ("timelapse_type", serde_json::json!("0")),
        ("enable_wrapping_detection", serde_json::json!("0")),
        ("layer_height", serde_json::json!("0.2")),
        (
            "flush_volumes_matrix",
            serde_json::json!([
                "0", "300", "20", "300", "0", "20", "20", "20", "0", "0", "300", "20", "300", "0",
                "20", "20", "20", "0"
            ]),
        ),
    ] {
        settings[key] = value;
    }
    let source = zip::ZipArchive::new(Cursor::new(GEOMETRY)).unwrap();
    let mut source = source;
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            bytes = serde_json::to_vec(&settings).unwrap();
        } else if name == "3D/3dmodel.model" {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 128 134 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 110 128 5\"",
                )
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 128 122 5\"",
                    "transform=\"2 0 0 0 1 0 0 0 1 140 128 15\"",
                )
                .into_bytes();
        } else if name == "Metadata/model_settings.config" {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "key=\"extruder\" value=\"2\"",
                    "key=\"extruder\" value=\"1\"",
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

fn filament_map(gcode: &str) -> String {
    gcode
        .lines()
        .find(|line| line.starts_with("; filament_map = "))
        .unwrap()
        .to_owned()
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
fn both_support_only_filaments_prefer_bowden_group() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("support-bowden-count-")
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
    assert_eq!(filament_map(&ares), filament_map(&native), "{root:?}");
    assert_eq!(filament_map(&ares), "; filament_map = 1,2,2", "{root:?}");
}
