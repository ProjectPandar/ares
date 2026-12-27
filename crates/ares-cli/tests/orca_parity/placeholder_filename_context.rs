use crate::OrcaRunner;
use serde_json::{Value, json};
use std::io::Cursor;
use std::process::Command;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

fn project(filename_format: &str) -> Vec<u8> {
    rewrite(CONTROL, |config| {
        config["filename_format"] = json!(filename_format);
    })
}

fn run_cli(
    bin: &std::path::Path,
    dir: &std::path::Path,
    project: &[u8],
) -> (i32, String, Vec<String>) {
    let input = dir.join("input.3mf");
    std::fs::write(&input, project).unwrap();
    let out = dir.join("out");
    std::fs::create_dir_all(out.join("plate_1.gcode")).unwrap();
    let output = Command::new(bin)
        .current_dir(dir)
        .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
        .output()
        .unwrap();
    let mut files = Vec::new();
    for entry in walk(&out) {
        if entry.is_file() && entry.extension().is_some_and(|ext| ext == "gcode") {
            let relative = entry
                .strip_prefix(&out)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            files.push(relative);
        }
    }
    files.sort();
    let stderr = String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|line| !line.contains("result.json"))
        .collect::<Vec<_>>()
        .join("\n");
    (output.status.code().unwrap_or(-1), stderr, files)
}

fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return result;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            result.extend(walk(&path));
        } else {
            result.push(path);
        }
    }
    result
}

#[test]
fn filename_format_accepts_full_config_and_stats_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let format = "slice4_{plate_number}_{num_filaments}_{num_objects}_{input_filename_base}_{version}_{accel_to_decel_factor}_{filament_type[0]}_{nozzle_diameter[0]}.gcode";
    let project = project(format);
    let root = tempfile::Builder::new()
        .prefix("slice4-filename-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    std::fs::create_dir_all(&native_dir).unwrap();
    std::fs::create_dir_all(&ares_dir).unwrap();
    let native = run_cli(runner.bin(), &native_dir, &project);
    let ares = run_cli(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &project,
    );
    assert_eq!(native.0, ares.0, "exit code");
    assert_eq!(native.2, ares.2, "rendered filenames");
    assert!(
        native
            .2
            .iter()
            .any(|name| name.contains("slice4_01_1_1_cube10_2.5.0_50_PLA_0.4.gcode"))
    );
    assert!(!native.2.iter().any(|name| name.contains('{')));
}

#[test]
fn filename_format_refuses_gcode_runtime_names_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = project("slice4_{current_extruder}.gcode");
    let root = tempfile::Builder::new()
        .prefix("slice4-filename-runtime-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    std::fs::create_dir_all(&native_dir).unwrap();
    std::fs::create_dir_all(&ares_dir).unwrap();
    let native = run_cli(runner.bin(), &native_dir, &project);
    let ares = run_cli(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &project,
    );
    assert_ne!(native.0, 0);
    assert_eq!(native.0, ares.0);
    assert!(native.1.contains("Not a variable name"));
    assert!(native.1.contains("current_extruder"));
    assert_eq!(native.1.trim(), ares.1.trim());
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
