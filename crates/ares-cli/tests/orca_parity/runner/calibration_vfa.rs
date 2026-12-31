//! `Plater::calib_VFA` preparation compared with the pinned probe:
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
    vfa_layer_height: f64,
    resize: bool,
    extruder_id: i32,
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

fn check_edits(edits: &ares_core::CalibrationPresetEdits, case: &Case, expected: &Value) {
    let label = case.label;
    for (key, value) in [
        ("timelapse_type", "0"),
        ("wall_loops", "1"),
        ("alternate_extra_wall", "0"),
        ("top_shell_layers", "0"),
        ("bottom_shell_layers", "1"),
        ("sparse_infill_density", "0%"),
        ("detect_thin_wall", "0"),
        ("spiral_mode", "1"),
        ("enable_wrapping_detection", "0"),
        ("precise_z_height", "0"),
    ] {
        let actual = edit_token(edits, "process", key)
            .unwrap_or_else(|| panic!("{label}: missing process {key}"));
        assert_eq!(actual, value, "{label}: process {key}");
    }
    let overhang = edit_token(edits, "process", "enable_overhang_speed")
        .unwrap_or_else(|| panic!("{label}: missing process enable_overhang_speed"));
    assert!(
        !overhang.is_empty() && overhang.split(',').all(|value| value == "0"),
        "{label}: process enable_overhang_speed {overhang}"
    );
    assert_eq!(
        edit_token(edits, "printer", "resonance_avoidance").as_deref(),
        Some("0"),
        "{label}: printer resonance_avoidance"
    );
    assert_eq!(
        edit_token(edits, "filament", "slow_down_layer_time").as_deref(),
        Some("0"),
        "{label}: filament slow_down_layer_time"
    );
    if case.resize {
        let height = edit_token(edits, "process", "initial_layer_print_height")
            .unwrap_or_else(|| panic!("{label}: missing process initial_layer_print_height"));
        let height: f64 = height.parse().unwrap();
        let expected_height = expected["settings"]["initial_layer_print_height"]
            .as_f64()
            .unwrap();
        assert!(
            (height - expected_height).abs() <= 1e-6,
            "{label}: initial_layer_print_height {height} vs {expected_height}"
        );
    } else {
        assert!(
            edit_token(edits, "process", "initial_layer_print_height").is_none(),
            "{label}: initial_layer_print_height must not be edited"
        );
    }
}

/// The belt VFA tower keeps the original's spiral+brim conflict; the probe
/// records the prepared model before Print::validate rejects it.
fn run_belt_probe(
    probe: &Path,
    args: &[&str],
    extra: &[&str],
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
        .arg("vfa_prepare")
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(root.join("probe.gcode"))
        .arg(&receipt)
        .args(extra)
        .output()
        .unwrap();
    assert!(!output.status.success());
    serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap()
}

fn run_case(probe: &std::path::Path, case: Case) {
    let presets = presets(case.vendor, case.machine);
    let drc_path = resources().join("calib/vfa/vfa.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-vfa-{}-", case.label))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let start = case.start.to_string();
    let end = case.end.to_string();
    let step = case.step.to_string();
    let layer_height = case.vfa_layer_height.to_string();
    let resize = if case.resize { "1" } else { "0" };
    let overrides_json =
        combined_overrides(&case.printer, &case.process, &case.filament, &case.project);
    let extra = [step.as_str(), layer_height.as_str(), resize];
    let (probe_result, expected_gcode) = if case.label == "belt-printer" {
        (
            run_belt_probe(
                probe,
                &[&start, &end, &base_text],
                &extra,
                &overrides_json,
                &root,
            ),
            None,
        )
    } else {
        let (result, gcode) = run_probe(
            probe,
            ProbeCase {
                mode: "vfa_prepare",
                args: &[&start, &end, &base_text],
                extra: &extra,
                overrides: &overrides_json,
            },
            &root,
        );
        (result, Some(gcode))
    };
    let base_edits = base_edits(&presets, &case.printer, &case.process, &case.filament);
    let project_overrides =
        ConfigOverrides::from_json(case.project.to_string().as_bytes()).unwrap();
    let base_overrides = base_edits.with_overrides(project_overrides).unwrap();
    let params = CalibParams {
        mode: CalibMode::VfaTower,
        extruder_id: case.extruder_id,
        start: case.start,
        end: case.end,
        step: case.step,
        vfa_layer_height: case.vfa_layer_height,
        nozzle_based_resize: case.resize,
        ..CalibParams::default()
    };
    let rt = runtime();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_vfa(
            drc,
            request(&presets, &base_overrides, "vfa.drc"),
            params,
        ))
        .unwrap();
    let expected = &probe_result["prepare"];
    check_object_config(&session, &expected["object_config"], case.label);
    compare_geometry(&session, &expected["geometry"], case.label);
    check_edits(&edits, &case, expected);
    let Some(expected_gcode) = expected_gcode else {
        return;
    };
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &case.project);
    let actual = rt
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "vfa.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    compare_gcode(&expected_gcode, &actual.gcode, &root, case.label);
}

#[test]
fn vfa_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let cases = [
        Case {
            label: "h2d-two-nozzles",
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: true,
            extruder_id: 1,
            printer: json!({"nozzle_diameter": "0.4,0.4"}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "belt-printer",
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: true,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.8-resize-on",
            vendor: "Creality",
            machine: "Creality Ender-3 0.8 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: true,
            extruder_id: 0,
            printer: json!({"printable_area": ["0x0", "250x0", "250x250", "0x250"]}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.8-resize-off",
            vendor: "Creality",
            machine: "Creality Ender-3 0.8 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: false,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.2",
            vendor: "Creality",
            machine: "Creality Ender-3 0.2 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: true,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "voron-other-flavour",
            vendor: "Voron",
            machine: "Voron 2.4 250 0.4 nozzle",
            start: 40.0,
            end: 200.0,
            step: 10.0,
            vfa_layer_height: 0.0,
            resize: true,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "auto-adjust-layer-height",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 40.0,
            end: 180.0,
            step: 10.0,
            vfa_layer_height: 0.16,
            resize: true,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "end-lowered-min-layer",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 40.0,
            end: 120.0,
            step: 10.0,
            vfa_layer_height: 0.1,
            resize: true,
            extruder_id: 0,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "no-cut",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 40.0,
            end: 200.0,
            step: 1.0,
            vfa_layer_height: 0.0,
            resize: false,
            extruder_id: 0,
            printer: json!({"printable_height": "400"}),
            process: json!({"layer_height": "0.3"}),
            filament: json!({}),
            project: json!({}),
        },
    ];
    for case in cases {
        run_case(&probe, case);
    }
}
