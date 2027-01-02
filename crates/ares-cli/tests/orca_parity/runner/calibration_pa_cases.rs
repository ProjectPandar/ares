//! PA Line and PA Pattern cases across printers, writer state and plates,
//! compared with the extracted probe (complete G-code, custom G-code and
//! prepared geometry).

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, PlaterSession, SlicerContext,
};
use serde_json::json;

use super::calibration_pa_helpers::{
    ProbeCase, base_edits, compare_pa_gcode, merge_edits, request, run_probe, runtime,
};
use super::calibration_pa_methods::check_custom_gcode_map;
use super::calibration_pa_runners::{PaLineCase, PaPatternCase, pa_line_case, pa_pattern_case};
use super::calibration_temperature_prepare::{base_project, colour_overrides, presets, resources};

#[test]
fn pressure_advance_line_cases_match_probe() {
    pa_line_case(PaLineCase {
        label: "x1c",
        vendor: "BBL",
        machine: "Bambu Lab X1 Carbon 0.4 nozzle",
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    });
    pa_line_case(PaLineCase {
        label: "klipper-exclude",
        vendor: "Voron",
        machine: "Voron 2.4 250 0.4 nozzle",
        printer: json!({}),
        process: json!({"exclude_object": "1"}),
        filament: json!({}),
        project: json!({}),
    });
    pa_line_case(PaLineCase {
        label: "absolute-e",
        vendor: "Creality",
        machine: "Creality Ender-3 0.4 nozzle",
        printer: json!({"use_relative_e_distances": "0", "before_layer_change_gcode": ""}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    });
    pa_line_case(PaLineCase {
        label: "z-offset",
        vendor: "Creality",
        machine: "Creality Ender-3 0.4 nozzle",
        printer: json!({"z_offset": "0.1"}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    });
    pa_line_case(PaLineCase {
        label: "bed-corner",
        vendor: "Creality",
        machine: "Creality Ender-3 0.4 nozzle",
        printer: json!({"printable_area": ["0x0", "200x0", "200x200", "100x220", "0x200"]}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    });
    pa_line_case(PaLineCase {
        label: "two-nozzles-second",
        vendor: "BBL",
        machine: "Bambu Lab H2D 0.4 nozzle",
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({"filament_map": ["2"]}),
    });
}

#[test]
fn pressure_advance_pattern_printer_and_object_cases_match_probe() {
    let params = CalibParams {
        mode: CalibMode::PaPattern,
        start: 0.0,
        end: 0.02,
        step: 0.005,
        print_numbers: true,
        ..CalibParams::default()
    };
    pa_pattern_case(PaPatternCase {
        label: "x1c",
        vendor: "BBL",
        machine: "Bambu Lab X1 Carbon 0.4 nozzle",
        params: params.clone(),
        extra: &["0.005"],
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
        edit_object_wall_loops: false,
    });
    pa_pattern_case(PaPatternCase {
        label: "klipper",
        vendor: "Voron",
        machine: "Voron 2.4 250 0.4 nozzle",
        params: params.clone(),
        extra: &["0.005"],
        printer: json!({}),
        process: json!({"exclude_object": "1"}),
        filament: json!({}),
        project: json!({}),
        edit_object_wall_loops: false,
    });
    let mut two_by_two = params.clone();
    two_by_two.accelerations = vec![500.0, 1000.0];
    two_by_two.speeds = vec![50.0, 100.0];
    pa_pattern_case(PaPatternCase {
        label: "2x2",
        vendor: "Creality",
        machine: "Creality Ender-3 0.4 nozzle",
        params: two_by_two,
        extra: &["0.005", "0", "500,1000", "50,100"],
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
        edit_object_wall_loops: false,
    });
    pa_pattern_case(PaPatternCase {
        label: "object-edit",
        vendor: "Creality",
        machine: "Creality Ender-3 0.4 nozzle",
        params,
        extra: &["0.005"],
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
        edit_object_wall_loops: true,
    });
}

#[test]
fn pressure_advance_pattern_second_plate_matches_probe() {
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
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let root = tempfile::Builder::new()
        .prefix("calibration-pa-pattern-plates-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let process = json!({"enable_prime_tower": "0"});
    let base_edits = base_edits(&presets, &json!({}), &process, &json!({}));
    let accelerations = "500,1000,1500,2000";
    let speeds = "50,100,150,200,250,300";
    let (prepared, _) = run_probe(
        &probe,
        ProbeCase {
            mode: "pa_pattern_prepare",
            args: &["0", "0.02", &base_text],
            extra: &["0.005", "0", accelerations, speeds],
            overrides: &process,
        },
        &root,
    );
    let plate_root = root.join("plate2");
    std::fs::create_dir_all(&plate_root).unwrap();
    let (plate2, expected_gcode) = run_probe(
        &probe,
        ProbeCase {
            mode: "pa_pattern_plate",
            args: &["0", "0.02", &base_text],
            extra: &["0.005", "2", accelerations, speeds],
            overrides: &process,
        },
        &plate_root,
    );
    let params = CalibParams {
        mode: CalibMode::PaPattern,
        start: 0.0,
        end: 0.02,
        step: 0.005,
        print_numbers: true,
        accelerations: vec![500.0, 1000.0, 1500.0, 2000.0],
        speeds: vec![50.0, 100.0, 150.0, 200.0, 250.0, 300.0],
        ..CalibParams::default()
    };
    let rt = runtime();
    let base_overrides = base_edits
        .with_overrides(ConfigOverrides::default())
        .unwrap();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            request(&presets, &base_overrides, "pressure_advance_test.drc"),
            params,
        ))
        .unwrap();
    assert!(session.plates().len() >= 2, "a second plate is required");
    check_custom_gcode_map(
        session.project().plates_custom_gcodes(),
        0,
        &prepared["prepare"]["custom_gcodes"],
        "pattern-plates",
    );
    let combined = merge_edits(&base_edits, &edits);
    let overrides = combined.with_overrides(colour_overrides(&session)).unwrap();
    let mut plate_request = request(&presets, &overrides, "pressure_advance_test.drc");
    plate_request.0.plate = Some(2);
    let actual = rt
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            plate_request,
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    check_custom_gcode_map(
        session.project().plates_custom_gcodes(),
        1,
        &plate2["resliced"]["custom_gcodes"],
        "pattern-plates",
    );
    check_custom_gcode_map(
        session.project().plates_custom_gcodes(),
        0,
        &prepared["prepare"]["custom_gcodes"],
        "pattern-plates",
    );
    compare_pa_gcode(
        &expected_gcode,
        &actual.gcode,
        &plate_root,
        "pattern-plates",
        true,
    );
}
