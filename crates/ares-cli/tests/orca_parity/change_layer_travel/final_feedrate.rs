//! `GCodeWriter::travel_to_xyz` final-branch feedrate parity
//! (`GCodeWriter.cpp:980-1143`, `GCodeWriter.hpp:223-230`, `GCode.cpp:3483-3496`).

use crate::{OrcaRunner, golden, runner::stages};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BY_OBJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/byobject-transition-lift-gate/gate-band.3mf");
const CUBE: &[u8] =
    include_bytes!("../../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");

#[test]
fn by_object_marlin2_uses_travel_speed_on_object_two_first_layer() {
    let bytes = patch_project_settings(BY_OBJECT, |cfg| {
        cfg["gcode_flavor"] = json!("marlin2");
        cfg["travel_speed"] = json!("300");
        cfg["initial_layer_travel_speed"] = json!("80%");
        cfg["z_hop"] = json!(["0"]);
        cfg["retract_when_changing_layer"] = json!(["1"]);
    });
    assert_whole_file_parity("by-object-marlin2-final-feedrate", &bytes, |native| {
        assert!(
            native
                .lines()
                .any(|line| line.starts_with("G1 ") && line.contains(" Z.2 F18000")),
            "expected Native object-2 Layer-0 XYZ descent at travel_speed F18000"
        );
    });
}

#[test]
fn by_object_klipper_uses_travel_speed_on_later_object_first_layer() {
    let bytes = patch_project_settings(BY_OBJECT, |cfg| {
        cfg["gcode_flavor"] = json!("klipper");
        cfg["gcode_label_objects"] = json!("1");
        cfg["exclude_object"] = json!("1");
        cfg["travel_speed"] = json!("300");
        cfg["initial_layer_travel_speed"] = json!("80%");
        cfg["z_hop"] = json!(["0"]);
        cfg["retract_when_changing_layer"] = json!(["1"]);
    });
    assert_whole_file_parity("by-object-klipper-final-feedrate", &bytes, |native| {
        assert!(
            native
                .lines()
                .any(|line| line.starts_with("G1 ") && line.contains(" Z.2 F18000")),
            "expected Native Klipper object-2 Layer-0 XYZ descent at travel_speed F18000"
        );
    });
}

#[test]
fn layer_zero_scarf_slope_and_detour_use_travel_speed_on_final_z_leg() {
    let bytes = patch_project_settings(CUBE, |cfg| {
        cfg["gcode_flavor"] = json!("marlin2");
        cfg["travel_speed"] = json!("300");
        cfg["initial_layer_travel_speed"] = json!("60%");
        cfg["z_hop"] = json!(["0"]);
        cfg["retract_when_changing_layer"] = json!(["0"]);
        cfg["seam_slope_type"] = json!("all");
        cfg["seam_slope_conditional"] = json!("0");
        cfg["seam_slope_start_height"] = json!("50%");
        cfg["seam_slope_entire_loop"] = json!("0");
        cfg["avoid_crossing_wall"] = json!("1");
    });
    assert_whole_file_parity("layer0-scarf-slope-detour-final-feedrate", &bytes, |_| {});
}

#[test]
fn belt_printer_keeps_pointwise_first_layer_travel_speed_control() {
    let bytes = patch_project_settings(CUBE, |cfg| {
        cfg["belt_printer"] = json!("1");
        cfg["belt_angle"] = json!("45");
        cfg["travel_speed"] = json!("300");
        cfg["initial_layer_travel_speed"] = json!("50%");
        cfg["z_hop"] = json!(["0"]);
    });
    assert_whole_file_parity("belt-pointwise-final-feedrate-control", &bytes, |native| {
        assert!(
            native.lines().any(|line| line.contains("F9000")),
            "expected belt printer to keep pointwise initial_layer_travel_speed F9000"
        );
    });
}

fn patch_project_settings(source: &[u8], mutate: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut mutate = Some(mutate);
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut cfg: Value = serde_json::from_slice(&data).unwrap();
            mutate
                .take()
                .expect("duplicate Metadata/project_settings.config")(&mut cfg);
            data = serde_json::to_vec_pretty(&cfg).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    assert!(mutate.is_none(), "missing Metadata/project_settings.config");
    writer.finish().unwrap().into_inner()
}

fn assert_whole_file_parity(label: &str, bytes: &[u8], check_native: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("travel-xyz-feedrate-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let input = root.path().join("input.3mf");
    let native_out = root.path().join("native");
    fs::write(&input, bytes).unwrap();
    fs::create_dir(&native_out).unwrap();
    let args = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        native_out.to_str().unwrap().into(),
        input.to_str().unwrap().into(),
    ];
    stages::run(runner.bin(), args, stages::Stage::Slice, root.path()).unwrap();
    let reference = fs::read(native_out.join("plate_1.gcode")).unwrap();
    check_native(std::str::from_utf8(&reference).unwrap());

    let ares_out = root.path().join("ares");
    fs::create_dir(&ares_out).unwrap();
    let cli = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&ares_out)
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        cli.status.success(),
        "{label}: ares failed: {}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let actual = fs::read(ares_out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&reference, &actual)
        .unwrap_or_else(|error| panic!("{label}: {error}"));
}
