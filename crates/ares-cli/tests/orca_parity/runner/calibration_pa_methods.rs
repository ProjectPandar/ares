//! PA Line and PA Pattern preparation/G-code compared with the extracted probe.

use std::path::Path;
use std::process::Command;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, SlicerContext,
};
use serde_json::Value;

use super::calibration_pressure_advance::check_pa_settings;
use super::calibration_temperature_prepare::{
    Presets, base_project, colour_overrides, compare_geometry, presets, resources,
};

fn run_probe_args(
    probe: &Path,
    mode: &str,
    args: &[&str],
    extra: &[&str],
    root: &Path,
) -> (Value, Vec<u8>) {
    let gcode = root.join("probe.gcode");
    let receipt = root.join("probe.json");
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let output = Command::new(probe)
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("ORCA_REPLAY_SEED", "0")
        .arg(mode)
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(&gcode)
        .arg(&receipt)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "probe {mode} failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        std::fs::read_to_string(&receipt).unwrap_or_default()
    );
    let value: Value = serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    (value, std::fs::read(&gcode).unwrap())
}

fn request<'a>(
    presets: &'a Presets,
    overrides: &'a ConfigOverrides,
    filename: &'a str,
) -> GuiProfileSliceRequest<'a> {
    GuiProfileSliceRequest(ProfileSliceRequest {
        filename,
        catalog_json: &presets.catalog,
        selection_json: &presets.selection,
        plate: None,
        overrides,
        placement: Placement::None,
    })
}

fn check_offsets(session: &PlaterSession, expected: &Value, label: &str) {
    let actual = session.project().objects();
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{label}: object count");
    for (index, (object, expected)) in actual.iter().zip(expected).enumerate() {
        let expected_offset = expected["offset"].as_array().unwrap();
        let transform = object.instances()[0].transform().to_column_major();
        for axis in 0..3 {
            let actual_value = transform[12 + axis];
            let expected_value = expected_offset[axis].as_f64().unwrap();
            assert!(
                (actual_value - expected_value).abs() <= 1e-2,
                "{label}: object {index} offset[{axis}] {actual_value} vs {expected_value}"
            );
        }
    }
}

fn check_custom_gcode_map(
    map: &std::collections::BTreeMap<i32, ares_core::CustomGCodeInfo>,
    expected: &Value,
    label: &str,
) {
    let expected = expected.as_array().unwrap();
    let actual = map.get(&0).expect("plate 0 custom gcodes");
    assert_eq!(
        actual.gcodes.len(),
        expected.len(),
        "{label}: custom gcode count"
    );
    for (index, (item, expected)) in actual.gcodes.iter().zip(expected).enumerate() {
        let expected_z = expected["print_z"].as_f64().unwrap();
        assert!(
            (item.print_z - expected_z).abs() <= 1e-4,
            "{label}: custom gcode {index} z {} vs {expected_z}",
            item.print_z
        );
        assert_eq!(
            item.extra,
            expected["extra"].as_str().unwrap(),
            "{label}: custom gcode {index} payload"
        );
    }
}

fn check_custom_gcodes(session: &PlaterSession, expected: &Value, label: &str) {
    check_custom_gcode_map(session.project().plates_custom_gcodes(), expected, label);
}

#[test]
fn pressure_advance_line_preparation_and_gcode_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/pressure_advance_test.drc");
    if !drc_path.is_file() {
        return;
    }
    let drc = std::fs::read(&drc_path).unwrap();
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let root = tempfile::Builder::new()
        .prefix("calibration-pa-line-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let args = ["0", "0.05", base_text.as_str()];
    let (probe_result, expected_gcode) =
        run_probe_args(&probe, "pa_line_prepare", &args, &["0.002", "1"], &root);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let base_overrides = ConfigOverrides::default();
    let params = CalibParams {
        mode: CalibMode::PaLine,
        start: 0.0,
        end: 0.05,
        step: 0.002,
        print_numbers: true,
        ..CalibParams::default()
    };
    let (mut session, edits) = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    compare_geometry(&session, &probe_result["prepare"]["geometry"], "pa-line");
    check_pa_settings(
        &session,
        &edits,
        &probe_result["prepare"]["config"],
        &presets,
        "pa-line",
    );
    let overrides = edits.with_overrides(colour_overrides(&session)).unwrap();
    let actual = runtime
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "pressure_advance_test.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    if let Err(diff) =
        crate::golden::compare_ordered_bytes_generator_only(&expected_gcode, &actual.gcode)
    {
        let _ = std::fs::write(root.join("actual.gcode"), &actual.gcode);
        panic!("pa-line: G-code diff: {diff}\nartifacts: {root:?}");
    }
}

#[test]
fn pressure_advance_pattern_preparation_and_gcode_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/pressure_advance_test.drc");
    if !drc_path.is_file() {
        return;
    }
    let drc = std::fs::read(&drc_path).unwrap();
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let root = tempfile::Builder::new()
        .prefix("calibration-pa-pattern-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let args = ["0", "0.02", base_text.as_str()];
    let (probe_result, expected_gcode) =
        run_probe_args(&probe, "pa_pattern_prepare", &args, &["0.005"], &root);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let base_overrides = ConfigOverrides::default();
    let params = CalibParams {
        mode: CalibMode::PaPattern,
        start: 0.0,
        end: 0.02,
        step: 0.005,
        print_numbers: true,
        ..CalibParams::default()
    };
    let (mut session, edits) = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    compare_geometry(&session, &probe_result["prepare"]["geometry"], "pa-pattern");
    check_pa_settings(
        &session,
        &edits,
        &probe_result["prepare"]["config"],
        &presets,
        "pa-pattern",
    );
    check_offsets(&session, &probe_result["prepare"]["geometry"], "pa-pattern");
    check_custom_gcodes(
        &session,
        &probe_result["prepare"]["custom_gcodes"],
        "pa-pattern",
    );
    let overrides = edits.with_overrides(colour_overrides(&session)).unwrap();
    let actual = runtime
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "pressure_advance_test.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    if let Err(diff) =
        crate::golden::compare_ordered_bytes_generator_only(&expected_gcode, &actual.gcode)
    {
        let _ = std::fs::write(root.join("actual.gcode"), &actual.gcode);
        panic!("pa-pattern: G-code diff: {diff}\nartifacts: {root:?}");
    }
}

#[test]
fn pressure_advance_pattern_reslice_regenerates_custom_gcode_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/pressure_advance_test.drc");
    if !drc_path.is_file() {
        return;
    }
    let drc = std::fs::read(&drc_path).unwrap();
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let root = tempfile::Builder::new()
        .prefix("calibration-pa-pattern-reslice-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let args = ["0", "0.02", base_text.as_str()];
    let (probe_result, expected_gcode) = run_probe_args(
        &probe,
        "pa_pattern_reslice",
        &args,
        &["0.005", "0.5"],
        &root,
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let base_overrides = ConfigOverrides::default();
    let params = CalibParams {
        mode: CalibMode::PaPattern,
        start: 0.0,
        end: 0.02,
        step: 0.005,
        print_numbers: true,
        ..CalibParams::default()
    };
    let (mut session, edits) = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    let mut changed_edits = edits.clone();
    changed_edits
        .process
        .as_mut()
        .expect("process calibration edits")
        .values
        .insert("line_width".to_owned(), serde_json::json!("0.5"));
    let overrides = changed_edits
        .with_overrides(colour_overrides(&session))
        .unwrap();
    let actual = runtime
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "pressure_advance_test.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    check_custom_gcode_map(
        session.project().plates_custom_gcodes(),
        &probe_result["resliced"]["custom_gcodes"],
        "pa-pattern-reslice",
    );
    if let Err(diff) =
        crate::golden::compare_ordered_bytes_generator_only(&expected_gcode, &actual.gcode)
    {
        let _ = std::fs::write(root.join("actual.gcode"), &actual.gcode);
        panic!("pa-pattern-reslice: G-code diff: {diff}\nartifacts: {root:?}");
    }
}
