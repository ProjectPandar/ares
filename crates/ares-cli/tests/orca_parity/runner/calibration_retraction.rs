//! `Plater::calib_retraction` preparation compared with the pinned probe:
//! object options, geometry, preset edits and complete G-code.

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, PlaterSession, SlicerContext,
};
use serde_json::{Value, json};

use super::calibration_pa_helpers::{
    ProbeCase, base_edits, combined_overrides, compare_gcode, merge_edits, request, run_probe,
    runtime, slice_overrides,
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

fn check_edits(edits: &ares_core::CalibrationPresetEdits, expected: &Value, label: &str) {
    let edit_token = |kind: &str, key: &str| {
        let edit = match kind {
            "printer" => edits.printer.as_ref(),
            "process" => edits.process.as_ref(),
            _ => edits.filament.as_ref(),
        };
        edit.and_then(|edit| edit.values.get(key)).map(token)
    };
    for (kind, key) in [
        ("process", "enable_wrapping_detection"),
        ("process", "wipe_inward"),
        ("printer", "resonance_avoidance"),
    ] {
        let actual =
            edit_token(kind, key).unwrap_or_else(|| panic!("{label}: missing {kind} {key}"));
        assert_eq!(
            actual,
            token(&expected["config"][key]),
            "{label}: {kind} {key}"
        );
    }
    let height = edit_token("process", "initial_layer_print_height")
        .unwrap_or_else(|| panic!("{label}: missing process initial_layer_print_height"));
    let height: f64 = height.parse().unwrap();
    let expected_height = expected["settings"]["initial_layer_print_height"]
        .as_f64()
        .unwrap();
    assert!(
        (height - expected_height).abs() <= 1e-6,
        "{label}: initial_layer_print_height {height} vs {expected_height}"
    );
    assert_eq!(
        edit_token("printer", "use_firmware_retraction").as_deref(),
        Some("0"),
        "{label}: use_firmware_retraction"
    );
    if let Some(actual) = edit_token("printer", "max_layer_height") {
        assert!(
            actual
                .split(',')
                .all(|value| value.parse::<f64>().is_ok_and(|value| value >= 0.05)),
            "{label}: printer max_layer_height {actual}"
        );
    }
}

fn run_case(probe: &std::path::Path, case: Case) {
    let presets = presets(case.vendor, case.machine);
    let drc_path = resources().join("calib/retraction/retraction_tower.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-retraction-{}-", case.label))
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
    let (probe_result, expected_gcode) = run_probe(
        probe,
        ProbeCase {
            mode: "retraction_prepare",
            args: &[&start, &end, &base_text],
            extra: &[&step],
            overrides: &overrides_json,
        },
        &root,
    );
    let base_edits = base_edits(&presets, &case.printer, &case.process, &case.filament);
    let project_overrides =
        ConfigOverrides::from_json(case.project.to_string().as_bytes()).unwrap();
    let base_overrides = base_edits.with_overrides(project_overrides).unwrap();
    let params = CalibParams {
        mode: CalibMode::RetractionTower,
        start: case.start,
        end: case.end,
        step: case.step,
        ..CalibParams::default()
    };
    let rt = runtime();
    let (mut session, edits) = rt
        .block_on(PlaterSession::calibrate_retraction(
            drc,
            request(&presets, &base_overrides, "retraction_tower.drc"),
            params,
        ))
        .unwrap();
    let expected = &probe_result["prepare"];
    check_object_config(&session, &expected["object_config"], case.label);
    compare_geometry(&session, &expected["geometry"], case.label);
    check_edits(&edits, expected, case.label);
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &case.project);
    let actual = rt
        .block_on(ares_core::slice_plater_with_profiles(
            &mut session,
            request(&presets, &overrides, "retraction_tower.drc"),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    compare_gcode(&expected_gcode, &actual.gcode, &root, case.label);
}

#[test]
fn retraction_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let cases = [
        Case {
            label: "h2d-two-nozzles",
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({"max_layer_height": "0.1,0.1"}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "belt-printer",
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            start: 0.0,
            end: 0.2,
            step: 0.1,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.8",
            vendor: "Creality",
            machine: "Creality Ender-3 0.8 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "ender-0.4",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.2",
            vendor: "Creality",
            machine: "Creality Ender-3 0.2 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "firmware-retraction",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({"use_firmware_retraction": "1", "max_layer_height": "0.1"}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
        Case {
            label: "nozzle-0.1-override",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 0.0,
            end: 0.4,
            step: 0.1,
            printer: json!({"nozzle_diameter": "0.1", "max_layer_height": "0.05"}),
            process: json!({}),
            filament: json!({}),
            project: json!({}),
        },
    ];
    for case in cases {
        run_case(&probe, case);
    }
}
