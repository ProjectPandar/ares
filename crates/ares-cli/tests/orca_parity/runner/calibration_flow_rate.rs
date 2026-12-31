//! Flow-rate calibration preparation compared with the original-derived probe:
//! per-object options/transforms, preset edits and complete G-code.

use std::path::Path;
use std::process::Command;

use ares_core::{
    ConfigOverrides, FlowRateParams, GenerationMetadata, PlaterSession, ProcessInfillPattern,
    SlicerContext,
};
use serde_json::{Value, json};

use super::calibration_pa_helpers::{
    base_edits, combined_overrides, compare_pa_gcode, first_available_processor, merge_edits,
    request, slice_overrides,
};
use super::calibration_temperature_prepare::{
    Presets, base_project, compare_geometry, presets, resources,
};

const FLOW_FILES: &str = "calib/filament_flow";

fn model_file(linear: bool, pass: i32) -> &'static str {
    match (linear, pass) {
        (true, 1) => "Orca-LinearFlow.3mf",
        (true, 2) => "Orca-LinearFlow_fine.3mf",
        (false, 1) => "flowrate-test-pass1.3mf",
        (false, 2) => "flowrate-test-pass2.3mf",
        _ => panic!("invalid flow-rate pass {pass}"),
    }
}

fn token(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join(","),
        Value::Bool(value) => u8::from(*value).to_string(),
        other => other.to_string(),
    }
}

fn token_bool(value: &str) -> bool {
    matches!(value, "1" | "true" | "True")
}

fn assert_token(actual: &str, expected: &str, label: &str, key: &str) {
    if let (Ok(left), Ok(right)) = (actual.parse::<f64>(), expected.parse::<f64>()) {
        assert!(
            (left - right).abs() <= 1e-4,
            "{label}: {key}: {left} vs {right}"
        );
        return;
    }
    assert_eq!(actual, expected, "{label}: {key}");
}

fn run_probe(
    probe: &Path,
    linear: bool,
    pass: i32,
    pattern: &str,
    base: &Path,
    root: &Path,
    overrides: &Value,
    no_gcode: bool,
) -> (Value, Option<Vec<u8>>) {
    let gcode = root.join("probe.gcode");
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
    let linear_text = if linear { "1" } else { "0" };
    let pass_text = pass.to_string();
    command
        .arg("flow_rate")
        .args(["0", "0", base.to_str().unwrap()])
        .arg(resources())
        .arg(&data)
        .arg(&gcode)
        .arg(&receipt)
        .args([linear_text, &pass_text, pattern]);
    if no_gcode {
        command.arg("no_gcode");
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "probe flow_rate failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        std::fs::read_to_string(&receipt).unwrap_or_default()
    );
    let value: Value = serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    let bytes = if no_gcode {
        None
    } else {
        Some(std::fs::read(&gcode).unwrap())
    };
    (value, bytes)
}

fn check_flow_objects(session: &PlaterSession, expected: &Value, label: &str) {
    let expected_objects = expected.as_array().unwrap();
    let objects = session.project().objects();
    assert_eq!(
        objects.len(),
        expected_objects.len(),
        "{label}: object count"
    );
    for (index, (object, expected)) in objects.iter().zip(expected_objects).enumerate() {
        assert_eq!(
            object.name(),
            expected["name"].as_str().unwrap(),
            "{label}: object {index} name"
        );
        let matrix = object.instances()[0].transform().to_column_major();
        let expected_matrix = expected["matrix"].as_array().unwrap();
        assert_eq!(expected_matrix.len(), 16, "{label}: object {index} matrix");
        for (at, value) in expected_matrix.iter().enumerate() {
            let expected_value = value.as_f64().unwrap();
            assert!(
                (matrix[at] - expected_value).abs() <= 1e-4,
                "{label}: object {index} transform[{at}] {} vs {expected_value}",
                matrix[at]
            );
        }
        let options = session.project().object_options(index);
        let expected_options = expected["config"].as_object().unwrap();
        for (key, value) in expected_options {
            let expected_token = token(value);
            let actual = options
                .get(key)
                .unwrap_or_else(|| panic!("{label}: object {index} missing {key}"));
            assert_token(
                actual,
                &expected_token,
                &format!("{label} object {index}"),
                key,
            );
        }
    }
}

fn check_flow_edits(edits: &ares_core::CalibrationPresetEdits, expected: &Value, label: &str) {
    let process = edits.process.as_ref().expect("flow-rate process edits");
    for (key, value) in expected["process"].as_object().unwrap() {
        let actual = process.values.get(key).unwrap_or_else(|| {
            panic!("{label}: process edit missing {key}");
        });
        assert_token(
            &token(actual),
            &token(value),
            &format!("{label} process edit"),
            key,
        );
    }
    let printer = edits.printer.as_ref().expect("flow-rate printer edits");
    let resonance = printer.values.get("resonance_avoidance").unwrap();
    assert_eq!(
        token_bool(&token(resonance)),
        token_bool(&token(&expected["printer"]["resonance_avoidance"])),
        "{label}: printer resonance_avoidance"
    );
    assert!(
        edits.filament.is_none(),
        "{label}: flow-rate preparation must not edit the filament preset"
    );
}

/// Model label IDs come from the ObjectBase allocation counter, which native
/// carries across plater history while Ares fresh model reads allocate no
/// history (docs/architecture/2026-11-11-3mf-instance-label-allocation.md).
/// Keep Ares output as emitted and map only the reference's label IDs by
/// their shared ascending position.
fn adapt_reference_label_ids(expected: &[u8], actual: &[u8]) -> Vec<u8> {
    let label_line = |bytes: &[u8]| -> Option<(Vec<String>, Vec<u8>)> {
        let line = bytes
            .split_inclusive(|&byte| byte == b'\n')
            .find(|line| line.starts_with(b"; model label id: "))?;
        let ids = line
            .strip_prefix(b"; model label id: ")
            .map(|rest| rest.strip_suffix(b"\n").unwrap_or(rest))?;
        let tokens: Vec<String> = std::str::from_utf8(ids)
            .unwrap()
            .split(',')
            .map(str::to_owned)
            .collect();
        assert!(
            tokens
                .iter()
                .all(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())),
            "invalid model label id line: {}",
            String::from_utf8_lossy(line)
        );
        Some((tokens, line.to_vec()))
    };
    let Some((expected_ids, _)) = label_line(expected) else {
        return expected.to_vec();
    };
    let Some((actual_ids, actual_line)) = label_line(actual) else {
        return expected.to_vec();
    };
    assert_eq!(expected_ids.len(), actual_ids.len(), "model label count");
    let map: std::collections::BTreeMap<&str, &str> = expected_ids
        .iter()
        .zip(&actual_ids)
        .map(|(old, new)| (old.as_str(), new.as_str()))
        .collect();
    let replace_list = |prefix: &[u8], tokens: &[u8]| -> Vec<u8> {
        let newline = tokens.ends_with(b"\n");
        let tokens = if newline {
            &tokens[..tokens.len() - 1]
        } else {
            tokens
        };
        let mut output = prefix.to_vec();
        for (index, token) in tokens.split(|&byte| byte == b',').enumerate() {
            if index != 0 {
                output.push(b',');
            }
            let text = std::str::from_utf8(token).unwrap();
            output.extend_from_slice(map.get(text).copied().unwrap_or(text).as_bytes());
        }
        if newline {
            output.push(b'\n');
        }
        output
    };
    let mut adapted = Vec::with_capacity(expected.len());
    for line in expected.split_inclusive(|&byte| byte == b'\n') {
        if line.starts_with(b"; model label id: ") {
            adapted.extend_from_slice(&actual_line);
        } else if let Some(prefix) = line
            .starts_with(b"; start printing object, unique label id: ")
            .then_some(b"; start printing object, unique label id: ".as_slice())
            .or_else(|| {
                line.starts_with(b"; stop printing object, unique label id: ")
                    .then_some(b"; stop printing object, unique label id: ".as_slice())
            })
        {
            let tail = &line[prefix.len()..];
            adapted.extend_from_slice(&replace_list(prefix, tail));
        } else if (line.starts_with(b"; object ids of layer ")
            || line.starts_with(b"; object ids of this layer"))
            && let Some(split) = line.windows(2).position(|window| window == b": ")
        {
            adapted.extend_from_slice(&replace_list(&line[..split + 2], &line[split + 2..]));
        } else {
            adapted.extend_from_slice(line);
        }
    }
    adapted
}

struct Case {
    label: &'static str,
    vendor: &'static str,
    machine: &'static str,
    linear: bool,
    pass: i32,
    pattern: ProcessInfillPattern,
    pattern_name: &'static str,
    printer: Value,
    process: Value,
    filament: Value,
    no_gcode: bool,
}

fn run_case(probe: &Path, case: Case) {
    let presets: Presets = presets(case.vendor, case.machine);
    let filename = model_file(case.linear, case.pass);
    let model_path = resources().join(FLOW_FILES).join(filename);
    assert!(
        model_path.is_file(),
        "{}: missing calibration model {}",
        case.label,
        model_path.display()
    );
    let model = std::fs::read(&model_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-flow-{}-", case.label))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let overrides_json =
        combined_overrides(&case.printer, &case.process, &case.filament, &json!({}));
    let (probe_result, probe_gcode) = run_probe(
        probe,
        case.linear,
        case.pass,
        case.pattern_name,
        &base,
        &root,
        &overrides_json,
        case.no_gcode,
    );
    let expected_flow = &probe_result["flow"];
    assert_eq!(
        expected_flow["project_name"].as_str().unwrap(),
        match (case.linear, case.pass) {
            (true, 1) => "Orca YOLO Flow Calibration",
            (true, 2) => "Orca YOLO Flow Calibration - Perfectionist version",
            (false, 1) => "Flowrate Test - Pass1",
            (false, 2) => "Flowrate Test - Pass2",
            _ => unreachable!(),
        },
        "{}: project title",
        case.label
    );
    let base_edits = base_edits(&presets, &case.printer, &case.process, &case.filament);
    let base_overrides = base_edits
        .with_overrides(ConfigOverrides::default())
        .unwrap();
    let params = FlowRateParams {
        linear: case.linear,
        pass: case.pass,
        pattern: case.pattern,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (mut session, edits) = runtime
        .block_on(PlaterSession::calibrate_flow_rate(
            model,
            request(&presets, &base_overrides, filename),
            params,
        ))
        .unwrap();
    compare_geometry(&session, &probe_result["prepare"]["geometry"], case.label);
    check_flow_objects(&session, &expected_flow["objects"], case.label);
    check_flow_edits(&edits, expected_flow, case.label);
    if !case.no_gcode {
        let combined = merge_edits(&base_edits, &edits);
        let overrides = slice_overrides(&session, &combined, &json!({}));
        let actual = runtime
            .block_on(ares_core::slice_plater_with_profiles(
                &mut session,
                request(&presets, &overrides, filename),
                true,
                GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
                SlicerContext::new(0),
            ))
            .unwrap();
        let reference = adapt_reference_label_ids(probe_gcode.as_deref().unwrap(), &actual.gcode);
        compare_pa_gcode(&reference, &actual.gcode, &root, case.label, false);
    }
}

#[test]
fn flow_rate_cases_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let cases = [
        Case {
            label: "linear-pass1-archimedean",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            linear: true,
            pass: 1,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({"filament_flow_ratio": "0.95"}),
            no_gcode: false,
        },
        Case {
            label: "linear-pass2-monotonic",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            linear: true,
            pass: 2,
            pattern: ProcessInfillPattern::Monotonic,
            pattern_name: "monotonic",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: false,
        },
        Case {
            label: "percent-pass1",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            linear: false,
            pass: 1,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: false,
        },
        Case {
            label: "percent-pass2",
            vendor: "Creality",
            machine: "Creality Ender-3 0.4 nozzle",
            linear: false,
            pass: 2,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: false,
        },
        Case {
            label: "nozzle-0.8-spread",
            vendor: "Creality",
            machine: "Creality Ender-3 0.8 nozzle",
            linear: true,
            pass: 1,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: false,
        },
        Case {
            label: "h2d-two-nozzles",
            vendor: "BBL",
            machine: "Bambu Lab H2D 0.4 nozzle",
            linear: false,
            pass: 1,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: false,
        },
        Case {
            label: "belt-preparation",
            vendor: "IdeaFormer",
            machine: "IdeaFormer IR3 V2 0.4 nozzle",
            linear: false,
            pass: 1,
            pattern: ProcessInfillPattern::ArchimedeanChords,
            pattern_name: "archimedean",
            printer: json!({}),
            process: json!({}),
            filament: json!({}),
            no_gcode: true,
        },
    ];
    for case in cases {
        run_case(&probe, case);
    }
}
