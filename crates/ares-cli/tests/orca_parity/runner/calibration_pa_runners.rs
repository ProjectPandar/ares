//! PA Line and PA Pattern case runners comparing probe preparation and
//! complete G-code with the session slice.

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, PlaterSession, SlicerContext,
};
use serde_json::Value;

use super::calibration_pa_helpers::{
    ProbeCase, base_edits, check_offsets, combined_overrides, compare_gcode, merge_edits,
    prime_tower_off, request, run_probe, runtime, slice_overrides,
};
use super::calibration_pa_methods::check_custom_gcode_map;
use super::calibration_pressure_advance::check_pa_settings;
use super::calibration_temperature_prepare::{base_project, compare_geometry, presets, resources};

pub(super) struct PaPatternCase<'a> {
    pub label: &'a str,
    pub vendor: &'a str,
    pub machine: &'a str,
    pub params: CalibParams,
    pub extra: &'a [&'a str],
    pub printer: Value,
    pub process: Value,
    pub filament: Value,
    pub project: Value,
    pub edit_object_wall_loops: bool,
}

pub(super) fn pa_pattern_case(case: PaPatternCase<'_>) {
    let PaPatternCase {
        label,
        vendor,
        machine,
        params,
        extra,
        printer,
        process,
        filament,
        project,
        edit_object_wall_loops,
    } = case;
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/pressure_advance_test.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let process = prime_tower_off(process);
    let presets = presets(vendor, machine);
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-pa-pattern-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let overrides_json = combined_overrides(&printer, &process, &filament, &project);
    let mode = if edit_object_wall_loops {
        "pa_pattern_object_edit"
    } else {
        "pa_pattern_prepare"
    };
    let (probe_result, expected_gcode) = run_probe(
        &probe,
        ProbeCase {
            mode,
            args: &["0", "0.02", &base_text],
            extra,
            overrides: &overrides_json,
        },
        &root,
    );
    let base_edits = base_edits(&presets, &printer, &process, &filament);
    let project_overrides = ConfigOverrides::from_json(project.to_string().as_bytes()).unwrap();
    let base_overrides = base_edits.with_overrides(project_overrides).unwrap();
    let rt = runtime();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    compare_geometry(&session, &probe_result["prepare"]["geometry"], label);
    check_offsets(&session, &probe_result["prepare"]["geometry"], label);
    let combined = merge_edits(&base_edits, &edits);
    check_pa_settings(
        &session,
        &combined,
        &probe_result["prepare"]["config"],
        &presets,
        label,
    );
    if edit_object_wall_loops {
        session
            .set_object_option(0, "wall_loops", Some("4"))
            .unwrap();
    } else {
        check_custom_gcode_map(
            session.project().plates_custom_gcodes(),
            0,
            &probe_result["prepare"]["custom_gcodes"],
            label,
        );
    }
    let overrides = slice_overrides(&session, &combined, &project);
    let actual = rt
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "pressure_advance_test.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    if edit_object_wall_loops {
        check_custom_gcode_map(
            session.project().plates_custom_gcodes(),
            0,
            &probe_result["resliced"]["custom_gcodes"],
            label,
        );
    }
    compare_gcode(&expected_gcode, &actual.gcode, &root, label);
}

pub(super) struct PaLineCase<'a> {
    pub label: &'a str,
    pub vendor: &'a str,
    pub machine: &'a str,
    pub printer: Value,
    pub process: Value,
    pub filament: Value,
    pub project: Value,
}

pub(super) fn pa_line_case(case: PaLineCase<'_>) {
    let PaLineCase {
        label,
        vendor,
        machine,
        printer,
        process,
        filament,
        project,
    } = case;
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/pressure_advance_test.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let process = prime_tower_off(process);
    let presets = presets(vendor, machine);
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-pa-line-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let overrides_json = combined_overrides(&printer, &process, &filament, &project);
    let (probe_result, expected_gcode) = run_probe(
        &probe,
        ProbeCase {
            mode: "pa_line_prepare",
            args: &["0", "0.05", &base_text],
            extra: &["0.002", "1"],
            overrides: &overrides_json,
        },
        &root,
    );
    let base_edits = base_edits(&presets, &printer, &process, &filament);
    let project_overrides = ConfigOverrides::from_json(project.to_string().as_bytes()).unwrap();
    let base_overrides = base_edits.with_overrides(project_overrides).unwrap();
    let params = CalibParams {
        mode: CalibMode::PaLine,
        start: 0.0,
        end: 0.05,
        step: 0.002,
        print_numbers: true,
        ..CalibParams::default()
    };
    let rt = runtime();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    compare_geometry(&session, &probe_result["prepare"]["geometry"], label);
    let combined = merge_edits(&base_edits, &edits);
    check_pa_settings(
        &session,
        &combined,
        &probe_result["prepare"]["config"],
        &presets,
        label,
    );
    let overrides = slice_overrides(&session, &combined, &project);
    let actual = rt
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "pressure_advance_test.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    compare_gcode(&expected_gcode, &actual.gcode, &root, label);
}
