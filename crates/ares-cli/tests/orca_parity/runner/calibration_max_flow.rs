//! `Plater::calib_max_vol_speed` preparation compared with the pinned probe:
//! object options, geometry, preset edits and complete G-code.

use std::path::Path;
use std::process::Command;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, PlaterSession, SlicerContext,
};
use serde_json::{Value, json};

use super::calibration_pa_helpers::{
    ProbeCase, base_edits, combined_overrides, compare_gcode, first_available_processor,
    merge_edits, request, run_probe, runtime, slice_overrides,
};
use super::calibration_temperature_prepare::{
    base_project, check_object_config, compare_geometry, presets, resources,
};

struct Case {
    label: &'static str,
    vendor: &'static str,
    machine: &'static str,
    start: f64,
    end: f64,
    step: f64,
    printer: Value,
    process: Value,
    filament: Value,
    project: Value,
}

fn token(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join(","),
        other => other.to_string(),
    }
}

fn edit_token(edits: &ares_core::CalibrationPresetEdits, kind: &str, key: &str) -> Option<String> {
    let edit = match kind {
        "printer" => edits.printer.as_ref(),
        "process" => edits.process.as_ref(),
        _ => edits.filament.as_ref(),
    };
    edit.and_then(|edit| edit.values.get(key)).map(token)
}

fn check_edits(edits: &ares_core::CalibrationPresetEdits, nozzle: f64, label: &str) {
    for (key, expected) in [
        ("timelapse_type", "0"),
        ("spiral_mode", "1"),
        ("spiral_starting_flow_ratio", "1"),
        ("max_volumetric_extrusion_rate_slope", "0"),
        ("enable_wrapping_detection", "0"),
    ] {
        let actual = edit_token(edits, "process", key)
            .unwrap_or_else(|| panic!("{label}: missing process {key}"));
        assert_eq!(actual, expected, "{label}: process {key}");
    }
    assert_eq!(
        edit_token(edits, "printer", "resonance_avoidance").as_deref(),
        Some("0"),
        "{label}: printer resonance_avoidance"
    );
    if let Some(actual) = edit_token(edits, "printer", "max_layer_height") {
        let layer_height = nozzle * 0.8;
        for value in actual.split(',') {
            let value: f64 = value.parse().unwrap();
            assert!(
                value >= layer_height - 1e-6,
                "{label}: printer max_layer_height {actual}"
            );
        }
    }
    let speed = edit_token(edits, "filament", "filament_max_volumetric_speed")
        .unwrap_or_else(|| panic!("{label}: missing filament filament_max_volumetric_speed"));
    for value in speed.split(',') {
        let value: f64 = value.parse().unwrap();
        assert!(
            value >= 200.0,
            "{label}: filament_max_volumetric_speed {speed}"
        );
    }
    assert_eq!(
        edit_token(edits, "filament", "slow_down_layer_time").as_deref(),
        Some("0"),
        "{label}: filament slow_down_layer_time"
    );
}

/// The belt max-flow tower keeps the original's spiral+brim conflict; the
/// probe records the prepared model before Print::validate rejects it.
fn run_belt_probe(
    probe: &Path,
    args: &[&str],
    step: &str,
    overrides: &Value,
    root: &Path,
) -> Value {
    let receipt = root.join("probe.json");
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let overrides_path = root.join("overrides.json");
    let mut command = Command::new(probe);
    command
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("ORCA_REPLAY_SEED", "0")
        .env("ORCA_REPLAY_CPU", first_available_processor().to_string())
        .env_remove("ORCA_CALIBRATION_OVERRIDES");
    if overrides
        .as_object()
        .is_some_and(|object| !object.is_empty())
    {
        std::fs::write(&overrides_path, overrides.to_string()).unwrap();
        command.env("ORCA_CALIBRATION_OVERRIDES", &overrides_path);
    }
    let output = command
        .arg("max_flow_prepare")
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(root.join("probe.gcode"))
        .arg(&receipt)
        .arg(step)
        .output()
        .unwrap();
    assert!(!output.status.success());
    serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap()
}

fn run_case(probe: &std::path::Path, case: Case) {
    let presets = presets(case.vendor, case.machine);
    let drc_path = resources().join("calib/volumetric_speed/SpeedTestStructure.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-max-flow-{}-", case.label))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let start = case.start.to_string();
    let end = case.end.to_string();
    let step = case.step.to_string();
    let overrides_json =
        combined_overrides(&case.printer, &case.process, &case.filament, &case.project);
    let (probe_result, expected_gcode, expected_error) = if case.label == "belt-printer" {
        let result = run_belt_probe(
            probe,
            &[&start, &end, &base_text],
            &step,
            &overrides_json,
            &root,
        );
        let error = result["exception"].as_str().unwrap().to_owned();
        (result, None, Some(error))
    } else {
        let (result, gcode) = run_probe(
            probe,
            ProbeCase {
                mode: "max_flow_prepare",
                args: &[&start, &end, &base_text],
                extra: &[&step],
                overrides: &overrides_json,
            },
            &root,
        );
        (result, Some(gcode), None)
    };
    let base_edits = base_edits(&presets, &case.printer, &case.process, &case.filament);
    let project_overrides =
        ConfigOverrides::from_json(case.project.to_string().as_bytes()).unwrap();
    let base_overrides = base_edits.with_overrides(project_overrides).unwrap();
    let params = CalibParams {
        mode: CalibMode::VolSpeedTower,
        start: case.start,
        end: case.end,
        step: case.step,
        ..CalibParams::default()
    };
    let rt = runtime();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_max_flow(
            drc,
            request(&presets, &base_overrides, "SpeedTestStructure.drc"),
            params,
        ))
        .unwrap();
    let expected = &probe_result["prepare"];
    let nozzle = session
        .project()
        .settings()
        .project
        .print
        .nozzle_diameter
        .0
        .first()
        .map_or(0.0, |value| value.0);
    check_object_config(&session, &expected["object_config"], case.label);
    compare_geometry(&session, &expected["geometry"], case.label);
    check_edits(&edits, nozzle, case.label);
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &case.project);
    let result = rt.block_on(ares_core::slice_plater_with_profiles(
        &mut session,
        request(&presets, &overrides, "SpeedTestStructure.drc"),
        true,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        SlicerContext::new(0),
    ));
    if let Some(expected_error) = expected_error {
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            expected_error,
            "{}: belt slice error",
            case.label
        );
        return;
    }
    let actual = result.unwrap();
    compare_gcode(&expected_gcode.unwrap(), &actual.gcode, &root, case.label);
}

#[test]
fn max_flow_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let cases = [
        Case {
            label: "h2d-two-nozzles",
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            start: 5.0,
            end: 20.0,
            step: 0.5,
            printer: json!({"max_layer_height": "0.1,0.1"}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "belt-printer",
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            start: 5.0,
            end: 10.0,
            step: 0.5,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.8",
            vendor: "Creality",
            machine: "Creality Ender-3 0.8 nozzle",
            start: 5.0,
            end: 20.0,
            step: 0.5,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "ender-0.4",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 5.0,
            end: 20.0,
            step: 0.5,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "flow-ratio-0.95",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 5.0,
            end: 10.0,
            step: 0.5,
            printer: json!({}),
            process: json!({}),
            filament: json!({"filament_flow_ratio": "0.95"}),
            project: json!({}),
        },
        Case {
            label: "voron-other-flavour",
            vendor: "Voron",
            machine: "Voron 2.4 250 0.4 nozzle",
            start: 5.0,
            end: 20.0,
            step: 0.5,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "narrow-bed-x-scale",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 5.0,
            end: 10.0,
            step: 0.5,
            printer: json!({"printable_area": ["0x0", "150x0", "150x150", "0x150"]}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
    ];
    for case in cases {
        run_case(&probe, case);
    }
}
