use crate::{
    OrcaRunner, VendorProfiles,
    runner::{CaseInputs, native_api_cli::NativeCase, repo_root},
    select_printer,
};
use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
#[cfg(target_os = "linux")]
use std::fs;
use std::io::{Cursor, Read, Write};

const VENDOR: &str = "Creality";
const CONTROL_PRINTER: &str = "Creality K1 (0.4 nozzle)";
#[cfg(target_os = "linux")]
const P2S_VENDOR: &str = "BBL";
#[cfg(target_os = "linux")]
const P2S_PRINTER: &str = "Bambu Lab P2S 0.2 nozzle";

fn with_extruder_offset(project: &[u8], extruder_offset: Value) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["extruder_offset"] = extruder_offset.clone();
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[cfg(target_os = "linux")]
fn compare_stock_load_case(vendor: &str, printer: &str, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let presets = crate::load_settings_cli::preset_files(directory.path(), vendor, printer);
    let machine_process = format!("{};{}", presets[0], presets[1]);
    let filaments = presets[2..].join(";");
    fs::write(
        directory.path().join("cube10.stl"),
        crate::runner::placed_cube(
            &fs::read(crate::runner::repo_root().join("tests/parity/cube10.stl")).unwrap(),
        ),
    )
    .unwrap();
    crate::load_settings_cli::stages_run(
        &runner,
        directory.path(),
        &[
            "--slice",
            "0",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "--arrange",
            "0",
            "--outputdir",
            "native-output",
            "cube10.stl",
        ],
    );
    let native = fs::read(directory.path().join("native-output/plate_1.gcode")).unwrap();
    let output = crate::runner::application::cli_command()
        .current_dir(directory.path())
        .args([
            "slice",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "-o",
            "ares.gcode",
            "cube10.stl",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected stock --load-settings/--load-filaments argv:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.path().join("ares.gcode")).unwrap();
    assert_eq!(
        crate::load_settings_cli::banner_normalized(&native),
        crate::load_settings_cli::banner_normalized(&ares),
        "stock preset whole-file divergence; artifacts {}",
        directory.path().display(),
    );
}

fn compare_3mf_case((vendor, printer): (&str, &str), extruder_offset: Value, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selection = select_printer(&profiles, vendor, printer).unwrap();
    let mut machine = profiles.machine(&selection.printer).unwrap();
    machine.insert("extruder_offset".into(), extruder_offset.clone());
    let process = profiles.process(&selection.process).unwrap();
    let filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    let exported = runner
        .export_case(
            &CaseInputs {
                label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &Map::new(),
            &repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    let project = with_extruder_offset(&exported.project, extruder_offset);
    let native = NativeCase::slice_live(&runner, &project, label);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[cfg(target_os = "linux")]
#[test]
fn p2s_02_point_vector_matches_native_with_uppercase_separator() {
    compare_stock_load_case(P2S_VENDOR, P2S_PRINTER, "point-vector-p2s-02-uppercase");
}

#[cfg(target_os = "linux")]
#[test]
fn k1_04_point_vector_control_matches_native() {
    compare_stock_load_case(VENDOR, CONTROL_PRINTER, "point-vector-k1-04-control");
}

#[test]
fn point_vector_missing_y_matches_native() {
    compare_3mf_case(
        (VENDOR, CONTROL_PRINTER),
        json!(["1.25"]),
        "point-vector-missing-y",
    );
}

#[test]
fn point_vector_numeric_suffix_matches_native() {
    compare_3mf_case(
        (VENDOR, CONTROL_PRINTER),
        json!(["1.25x-0.5tail"]),
        "point-vector-numeric-suffix",
    );
}

#[test]
fn point_vector_uppercase_x_matches_native() {
    compare_3mf_case(
        (VENDOR, CONTROL_PRINTER),
        json!(["0X0"]),
        "point-vector-uppercase-x",
    );
}

#[test]
fn point_vector_empty_element_matches_native() {
    compare_3mf_case(
        (VENDOR, CONTROL_PRINTER),
        json!(["1x2", "", "3x4"]),
        "point-vector-empty-element",
    );
}

#[test]
fn point_vector_leading_comma_matches_native() {
    compare_3mf_case(
        (VENDOR, CONTROL_PRINTER),
        json!(["", "1x2"]),
        "point-vector-leading-comma",
    );
}
