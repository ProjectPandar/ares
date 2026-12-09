//! `GCode::process_layer_change_gcode` (`GCode.cpp:6113-6119`) renders `layer_change_gcode` with the writer's current
//! filament as `current_filament_id` and that filament's nozzle as `current_nozzle_id`. The stock X2D template reads
//! both; the project is Native-exported from synthetic geometry and carries that template unchanged.
use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::Value;

use crate::runner::{OrcaRunner, native_api_cli::NativeCase, repo_root};

const PROJECT: &str = "tests/parity/preheat-normal-move-durations/x2d-two-prisms.3mf";
const MARKER: &str = "; LAYER_CHANGE_FILAMENT ";

#[test]
fn stock_x2d_layer_change_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fs::read(repo_root().join(PROJECT)).unwrap();
    let case = NativeCase::slice(&runner, &project, "layer-change-stock-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 3, 0, 0, 0,
    ));
}

#[test]
fn layer_change_publishes_the_current_filament_and_its_nozzle() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = with_marker(&fs::read(repo_root().join(PROJECT)).unwrap());
    let case = NativeCase::slice(&runner, &project, "layer-change-current-");
    let native = markers(&case.native);
    let (initial_filament, initial_nozzle) = (&native[0][1], &native[0][2]);
    assert!(
        native
            .iter()
            .any(|marker| &marker[1] != initial_filament && &marker[2] != initial_nozzle),
        "Native at {:?} never changes layer on another filament and nozzle: {native:?}",
        case.root
    );
    let output = case.root.join("ares.cli.gcode");
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(
        cli.status.success(),
        "CLI at {:?}: {}",
        case.root,
        String::from_utf8_lossy(&cli.stderr)
    );
    assert_eq!(markers(&fs::read_to_string(output).unwrap()), native);
}

/// Each layer change's `layer_num`, `current_filament_id` and `current_nozzle_id`.
fn markers(stream: &str) -> Vec<Vec<String>> {
    let markers: Vec<Vec<String>> = stream
        .lines()
        .filter_map(|line| line.strip_prefix(MARKER))
        .map(|values| values.split(' ').map(str::to_owned).collect())
        .collect();
    assert!(!markers.is_empty());
    markers
}

/// The project with one marker line after the stock `layer_change_gcode`, which stays unchanged before it, and the
/// key listed as the printer's own setting.
fn with_marker(project: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            let stock = config["layer_change_gcode"].as_str().unwrap();
            assert!(stock.contains("[current_filament_id]"));
            let template = format!(
                "{stock}\n{MARKER}{{layer_num}} {{current_filament_id}} {{current_nozzle_id}}\n"
            );
            config["layer_change_gcode"] = template.into();
            // The printer's slot (the last) lists the edited key, as a saved project does; an unlisted key takes
            // the system preset's value on load.
            let printer = config["different_settings_to_system"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            assert_eq!(printer, "");
            *printer = "layer_change_gcode".into();
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
