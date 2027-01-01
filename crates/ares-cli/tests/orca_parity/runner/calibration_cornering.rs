//! `Plater::Calib_Cornering` preparation and G-code compared with the pinned
//! probe: object options, geometry, preset edits and complete G-code.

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
    test_model: i32,
    printer: Value,
    process: Value,
    filament: Value,
    project: Value,
}

fn model_file(test_model: i32) -> (&'static str, &'static str) {
    if test_model == 0 {
        ("input_shaping", "ringing_tower.drc")
    } else if test_model == 1 {
        ("input_shaping", "fast_tower_test.drc")
    } else {
        ("cornering", "SCV-V2.drc")
    }
}

fn run_tolerant_probe(
    probe: &Path,
    args: &[String],
    test_model: &str,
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
        .arg("cornering_prepare")
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(root.join("probe.gcode"))
        .arg(&receipt)
        .arg(test_model)
        .output()
        .unwrap();
    assert!(!output.status.success());
    serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap()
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

fn check_edits(edits: &ares_core::CalibrationPresetEdits, case: &Case) {
    let label = case.label;
    for (key, expected) in [
        ("wall_loops", "1"),
        ("top_shell_layers", "0"),
        ("bottom_shell_layers", "1"),
        ("sparse_infill_density", "0%"),
        ("detect_thin_wall", "0"),
        ("spiral_mode", "1"),
        ("spiral_mode_smooth", "0"),
        ("bottom_surface_pattern", "rectilinear"),
        ("timelapse_type", "0"),
        ("precise_z_height", "0"),
    ] {
        let actual = edit_token(edits, "process", key)
            .unwrap_or_else(|| panic!("{label}: missing process {key}"));
        assert_eq!(actual, expected, "{label}: process {key}");
    }
    assert_eq!(
        edit_token(edits, "process", "layer_height"),
        None,
        "{label}: process layer_height"
    );
    assert_eq!(
        edit_token(edits, "process", "accel_to_decel_enable"),
        None,
        "{label}: process accel_to_decel_enable"
    );
    assert_eq!(
        edit_token(edits, "process", "accel_to_decel_factor"),
        None,
        "{label}: process accel_to_decel_factor"
    );
    assert_eq!(
        edit_token(edits, "printer", "resonance_avoidance").as_deref(),
        Some("0"),
        "{label}: printer resonance_avoidance"
    );
    assert_eq!(
        edit_token(edits, "printer", "input_shaping_emit").as_deref(),
        Some("1"),
        "{label}: printer input_shaping_emit"
    );
    assert_eq!(
        edit_token(edits, "printer", "input_shaping_type").as_deref(),
        Some("Disable"),
        "{label}: printer input_shaping_type"
    );
    assert_eq!(
        edit_token(edits, "filament", "slow_down_layer_time").as_deref(),
        Some("0"),
        "{label}: filament slow_down_layer_time"
    );
    assert_eq!(
        edit_token(edits, "filament", "slow_down_min_speed").as_deref(),
        Some("0"),
        "{label}: filament slow_down_min_speed"
    );
    assert_eq!(
        edit_token(edits, "filament", "slow_down_for_layer_cooling").as_deref(),
        Some("0"),
        "{label}: filament slow_down_for_layer_cooling"
    );
    let max_speed = edit_token(edits, "process", "outer_wall_speed")
        .unwrap_or_else(|| panic!("{label}: missing process outer_wall_speed"));
    assert!(!max_speed.is_empty(), "{label}: outer_wall_speed");
    let overhang = edit_token(edits, "process", "enable_overhang_speed")
        .unwrap_or_else(|| panic!("{label}: missing process enable_overhang_speed"));
    assert!(
        overhang.split(',').all(|value| value == "0"),
        "{label}: enable_overhang_speed {overhang}"
    );
    assert!(
        edit_token(edits, "process", "default_acceleration").is_some(),
        "{label}: missing process default_acceleration"
    );
    assert!(
        edit_token(edits, "process", "outer_wall_acceleration").is_some(),
        "{label}: missing process outer_wall_acceleration"
    );
    let flow = edit_token(edits, "filament", "filament_max_volumetric_speed")
        .unwrap_or_else(|| panic!("{label}: missing filament_max_volumetric_speed"));
    assert!(
        flow.split(',')
            .all(|value| value == "200" || value == "250"),
        "{label}: filament_max_volumetric_speed {flow}"
    );
    let end = case.end.to_string();
    let junction = case.label == "cornering-marlin2-junction"
        || (case.label == "cornering-h2d-two-nozzles"
            && edit_token(edits, "printer", "machine_max_junction_deviation").is_some());
    if junction {
        assert_eq!(
            edit_token(edits, "printer", "machine_max_junction_deviation").as_deref(),
            Some(end.as_str()),
            "{label}: machine_max_junction_deviation"
        );
        if case.label == "cornering-marlin2-junction" {
            assert_eq!(
                edit_token(edits, "process", "default_junction_deviation").as_deref(),
                Some("0"),
                "{label}: default_junction_deviation"
            );
        } else if let Some(value) = edit_token(edits, "process", "default_junction_deviation") {
            assert_eq!(value, "0", "{label}: default_junction_deviation");
        }
    } else {
        assert_eq!(
            edit_token(edits, "printer", "machine_max_jerk_x").as_deref(),
            Some(end.as_str()),
            "{label}: machine_max_jerk_x"
        );
        assert_eq!(
            edit_token(edits, "printer", "machine_max_jerk_y").as_deref(),
            Some(end.as_str()),
            "{label}: machine_max_jerk_y"
        );
        if case.label == "cornering-marlin2-jerk" {
            assert_eq!(
                edit_token(edits, "process", "default_jerk").as_deref(),
                Some("0"),
                "{label}: default_jerk"
            );
        }
    }
}

fn run_case(probe: &Path, case: Case) {
    let presets = presets(case.vendor, case.machine);
    let (directory, model_name) = model_file(case.test_model);
    let model_path = resources().join("calib").join(directory).join(model_name);
    assert!(model_path.is_file(), "missing {}", model_path.display());
    let model = std::fs::read(&model_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-cornering-{}-", case.label))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let overrides_json =
        combined_overrides(&case.printer, &case.process, &case.filament, &case.project);
    let args = vec![
        case.start.to_string(),
        case.end.to_string(),
        base_text.clone(),
    ];
    let test_model = case.test_model.to_string();
    let belt_prepare_only = case.label == "cornering-belt-ringing";
    let (probe_result, expected_gcode) = if belt_prepare_only {
        (
            run_tolerant_probe(probe, &args, &test_model, &overrides_json, &root),
            None,
        )
    } else {
        let (result, gcode) = run_probe(
            probe,
            ProbeCase {
                mode: "cornering_prepare",
                args: &[args[0].as_str(), args[1].as_str(), args[2].as_str()],
                extra: &[test_model.as_str()],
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
        mode: CalibMode::Cornering,
        start: case.start,
        end: case.end,
        test_model: case.test_model,
        ..CalibParams::default()
    };
    let rt = runtime();
    let result = rt.block_on(PlaterSession::calibrate_cornering(
        model,
        request(&presets, &base_overrides, model_name),
        params,
    ));
    let (mut session, edits) = result.unwrap();
    let expected = &probe_result["prepare"];
    check_object_config(&session, &expected["object_config"], case.label);
    compare_geometry(&session, &expected["geometry"], case.label);
    check_edits(&edits, &case);
    if belt_prepare_only {
        return;
    }
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &case.project);
    let sliced = rt.block_on(ares_core::slice_plater_with_profiles(
        &mut session,
        request(&presets, &overrides, model_name),
        true,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        SlicerContext::new(0),
    ));
    let actual = sliced.unwrap();
    compare_gcode(&expected_gcode.unwrap(), &actual.gcode, &root, case.label);
}

#[test]
fn cornering_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let base_case = |label, test_model| Case {
        label,
        vendor: "Voron",
        machine: "Voron 2.4 250 0.4 nozzle",
        start: 1.0,
        end: 15.0,
        test_model,
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    };
    let cases = [
        base_case("cornering-klipper-ringing", 0),
        base_case("cornering-klipper-fast", 1),
        base_case("cornering-klipper-scv", 2),
        Case {
            start: 2.0,
            end: 12.0,
            ..base_case("cornering-klipper-jerk", 2)
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2", "machine_max_junction_deviation": ["0"]}),
            process: json!({"default_jerk": ["0.5"]}),
            ..base_case("cornering-marlin2-jerk", 0)
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            start: 0.0,
            end: 0.25,
            printer: json!({"gcode_flavor": "marlin2", "machine_max_junction_deviation": ["0.01"]}),
            process: json!({"default_junction_deviation": ["0.05"]}),
            ..base_case("cornering-marlin2-junction", 1)
        },
        Case {
            printer: json!({"gcode_flavor": "reprapfirmware"}),
            ..base_case("cornering-rrf", 0)
        },
        Case {
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2"}),
            ..base_case("cornering-h2d-two-nozzles", 1)
        },
        Case {
            filament: json!({"filament_max_volumetric_speed": ["250"]}),
            ..base_case("cornering-high-flow-filament", 2)
        },
        Case {
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            ..base_case("cornering-belt-ringing", 0)
        },
    ];
    for case in cases {
        run_case(&probe, case);
    }
}
