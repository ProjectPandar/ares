//! `Plater::calib_input_shaping_freq` / `calib_input_shaping_damp`
//! preparation compared with the pinned probe: object options, geometry,
//! preset edits and complete G-code.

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
    damping: bool,
    start: f64,
    end: f64,
    freq_start_x: f64,
    freq_end_x: f64,
    freq_start_y: f64,
    freq_end_y: f64,
    shaper_type: &'static str,
    test_model: i32,
    printer: Value,
    process: Value,
    filament: Value,
    project: Value,
}

fn probe_args(case: &Case, base: &str) -> (Vec<String>, String) {
    let packed = if case.damping {
        format!(
            "{};{};{};{}",
            case.freq_start_x, case.freq_start_y, case.test_model, case.shaper_type
        )
    } else {
        format!(
            "{};{};{};{};{};{}",
            case.freq_start_x,
            case.freq_end_x,
            case.freq_start_y,
            case.freq_end_y,
            case.test_model,
            case.shaper_type
        )
    };
    let args = vec![
        case.start.to_string(),
        case.end.to_string(),
        base.to_owned(),
    ];
    (args, packed)
}

struct TolerantProbe<'a> {
    mode: &'a str,
    args: &'a [String],
    packed: &'a str,
}

fn run_tolerant_probe(
    probe: &Path,
    probe_case: TolerantProbe<'_>,
    overrides: &Value,
    root: &Path,
) -> Value {
    let TolerantProbe { mode, args, packed } = probe_case;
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
        .arg(mode)
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(root.join("probe.gcode"))
        .arg(&receipt)
        .arg(packed)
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
        ("accel_to_decel_enable", "1"),
        ("accel_to_decel_factor", "100%"),
        ("timelapse_type", "0"),
        ("precise_z_height", "0"),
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
    assert_eq!(
        edit_token(edits, "printer", "input_shaping_emit").as_deref(),
        Some("0"),
        "{label}: printer input_shaping_emit"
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
    assert_eq!(
        edit_token(edits, "process", "layer_height").as_deref(),
        if case.damping { None } else { Some("0.2") },
        "{label}: process layer_height"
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
}

fn run_case(probe: &Path, case: Case) {
    let presets = presets(case.vendor, case.machine);
    let model_name = if case.test_model < 1 {
        "ringing_tower.drc"
    } else {
        "fast_tower_test.drc"
    };
    let model_path = resources().join("calib/input_shaping").join(model_name);
    assert!(model_path.is_file(), "missing {}", model_path.display());
    let model = std::fs::read(&model_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-input-shaping-{}-", case.label))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap().to_owned();
    let overrides_json =
        combined_overrides(&case.printer, &case.process, &case.filament, &case.project);
    let mode = if case.damping {
        "input_shaping_damp_prepare"
    } else {
        "input_shaping_freq_prepare"
    };
    let (args, packed) = probe_args(&case, &base_text);
    let belt_prepare_only = case.label == "belt-ringing-flip";
    let legacy_error = case.label == "marlin-legacy-error";
    let (probe_result, expected_gcode) = if belt_prepare_only || legacy_error {
        (
            run_tolerant_probe(
                probe,
                TolerantProbe {
                    mode,
                    args: &args,
                    packed: &packed,
                },
                &overrides_json,
                &root,
            ),
            None,
        )
    } else {
        let (result, gcode) = run_probe(
            probe,
            ProbeCase {
                mode,
                args: &[args[0].as_str(), args[1].as_str(), args[2].as_str()],
                extra: &[packed.as_str()],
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
        mode: if case.damping {
            CalibMode::InputShapingDamp
        } else {
            CalibMode::InputShapingFreq
        },
        start: case.start,
        end: case.end,
        freq_start_x: case.freq_start_x,
        freq_end_x: case.freq_end_x,
        freq_start_y: case.freq_start_y,
        freq_end_y: case.freq_end_y,
        shaper_type: case.shaper_type.to_owned(),
        test_model: case.test_model,
        ..CalibParams::default()
    };
    let rt = runtime();
    let result = rt.block_on(async {
        if case.damping {
            PlaterSession::calibrate_input_shaping_damp(
                model,
                request(&presets, &base_overrides, model_name),
                params,
            )
            .await
        } else {
            PlaterSession::calibrate_input_shaping_freq(
                model,
                request(&presets, &base_overrides, model_name),
                params,
            )
            .await
        }
    });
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
    if legacy_error {
        let expected_error = probe_result["exception"].as_str().unwrap();
        assert_eq!(
            sliced.unwrap_err().to_string(),
            expected_error,
            "{}: slice error",
            case.label
        );
        return;
    }
    let actual = sliced.unwrap();
    compare_gcode(&expected_gcode.unwrap(), &actual.gcode, &root, case.label);
}

#[test]
fn input_shaping_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let base_case = |label, damping, test_model, shaper_type| Case {
        label,
        vendor: "Voron",
        machine: "Voron 2.4 250 0.4 nozzle",
        damping,
        start: if damping { 0.0 } else { 0.15 },
        end: if damping { 0.4 } else { 0.0 },
        freq_start_x: if damping { 30.0 } else { 15.0 },
        freq_end_x: if damping { 30.0 } else { 110.0 },
        freq_start_y: if damping { 30.0 } else { 15.0 },
        freq_end_y: if damping { 30.0 } else { 110.0 },
        shaper_type,
        test_model,
        printer: json!({}),
        process: json!({}),
        filament: json!({}),
        project: json!({}),
    };
    let mut cases = vec![
        base_case("freq-klipper-ringing", false, 0, "MZV"),
        base_case("freq-klipper-fast-xy", false, 1, "Default"),
        Case {
            freq_start_y: 20.0,
            freq_end_y: 120.0,
            ..base_case("freq-klipper-separate-xy", false, 1, "ZV")
        },
        Case {
            printer: json!({"gcode_flavor": "reprapfirmware"}),
            ..base_case("freq-rrf-same-range", false, 0, "MZV")
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2", "machine_max_junction_deviation": ["0.01"]}),
            ..base_case("freq-marlin2-junction", false, 1, "ZV")
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2", "machine_max_junction_deviation": ["0"]}),
            ..base_case("freq-marlin2-jerk", false, 0, "ZV")
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin"}),
            ..base_case("marlin-legacy-error", false, 0, "Default")
        },
        Case {
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            ..base_case("belt-ringing-flip", false, 0, "Default")
        },
        Case {
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2"}),
            ..base_case("freq-h2d-two-nozzles", false, 1, "EI")
        },
        Case {
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            printer: json!({"gcode_flavor": "marlin2", "machine_max_junction_deviation": ["0.01"]}),
            process: json!({"layer_height": "0.3"}),
            ..base_case("damp-marlin2-junction", true, 0, "ZV")
        },
        Case {
            filament: json!({
                "enable_pressure_advance": "0",
                "pressure_advance": "0.05",
                "adaptive_pressure_advance": "1"
            }),
            ..base_case("damp-klipper-pa-zeroed", true, 1, "MZV")
        },
    ];
    for case in cases.drain(..) {
        run_case(&probe, case);
    }
}
