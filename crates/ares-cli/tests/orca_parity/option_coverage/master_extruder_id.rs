//! Out-of-range `master_extruder_id` rows with stable Native results.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const X1C: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const H2D_TPU: &[u8] =
    include_bytes!("../../../../../tests/parity/master-extruder-id/stock-right-only.3mf");

fn h2d_all_pla() -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(H2D_TPU)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(settings["filament_type"], json!(["TPU", "PLA"]));
            assert_eq!(settings["filament_printable"], json!(["2", "3"]));
            settings["filament_type"] = json!(["PLA", "PLA"]);
            settings["filament_printable"] = json!(["3", "3"]);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("master-extruder-id-oob-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn compare_row(label: &str, input: &[u8], master: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    let argv = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--master-extruder-id",
        master,
        "input.3mf",
    ];
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let context = format!("{label} master={master}; {root:?}");
    assert_eq!(codes[1], codes[0], "exit code mismatch: {context}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel} mismatch: {context}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory mismatch: {context}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "00000.log mismatch: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json mismatch: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native_gcode), Some(ares_gcode)) => {
            compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
                .unwrap_or_else(|error| panic!("gcode mismatch: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}

#[test]
fn orca_parity_master_extruder_id_x1c_out_of_range_matches_native() {
    for master in ["0", "2", "-1", "99"] {
        compare_row("x1c", X1C, master);
    }
}

#[test]
fn orca_parity_master_extruder_id_h2d_tpu_out_of_range_matches_native() {
    for master in ["0", "3", "-1", "99"] {
        compare_row("h2d_tpu", H2D_TPU, master);
    }
}

#[test]
fn orca_parity_master_extruder_id_h2d_pla_out_of_range_matches_native() {
    let input = h2d_all_pla();
    for master in ["0", "3", "-1", "99"] {
        compare_row("h2d_pla", &input, master);
    }
}
