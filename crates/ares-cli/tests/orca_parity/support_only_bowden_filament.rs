//! Support-only filaments prefer the Bowden nozzle (v2.5.5 7c74e7d6).
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

const SOURCE: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);

fn project(support_only: bool) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let matrix = if support_only {
                [
                    0, 300, 20, 300, 0, 20, 20, 20, 0, 0, 300, 20, 300, 0, 20, 20, 20, 0,
                ]
            } else {
                [
                    0, 300, 300, 300, 0, 300, 300, 300, 0, 0, 300, 300, 300, 0, 300, 300, 300, 0,
                ]
            };
            settings["support_filament"] = serde_json::json!("1");
            settings["support_interface_filament"] =
                serde_json::json!(if support_only { "3" } else { "1" });
            settings["flush_volumes_matrix"] = serde_json::json!(
                matrix
                    .iter()
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>()
            );
            settings["enable_prime_tower"] = serde_json::json!("0");
            settings["enable_support"] = serde_json::json!("0");
            settings["enable_arc_fitting"] = serde_json::json!("0");
            settings["timelapse_type"] = serde_json::json!("0");
            settings["enable_wrapping_detection"] = serde_json::json!("0");
            bytes = serde_json::to_vec(&settings).unwrap();
        } else if name == "Metadata/model_settings.config" && support_only {
            let text = String::from_utf8(bytes).unwrap();
            let marker = "<metadata key=\"name\" value=\"ksr_fdmtest_v4.drc\" />\n    <metadata key=\"extruder\" value=\"3\" />";
            let replacement = "<metadata key=\"name\" value=\"ksr_fdmtest_v4.drc\" />\n    <metadata key=\"extruder\" value=\"1\" />";
            assert_eq!(text.matches(marker).count(), 1);
            bytes = text.replace(marker, replacement).into_bytes();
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
fn support_only_filament_prefers_bowden_nozzle() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for support_only in [true, false] {
        let root = tempfile::Builder::new()
            .prefix(&format!("support-bowden-{support_only}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("in.3mf");
        fs::write(&input, project(support_only)).unwrap();
        let native = run(runner.bin(), &root.join("native"), &input);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &input,
        );
        assert_eq!(
            filament_map(&ares),
            filament_map(&native),
            "support_only={support_only} {root:?}"
        );
    }
}
