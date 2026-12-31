//! PA Line and PA Pattern cases across printers, writer state and plates,
//! compared with the extracted probe (complete G-code, custom G-code and
//! prepared geometry).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use ares_core::{
    CalibrationPresetEdit, CalibrationPresetEdits, ConfigOverrides, GuiProfileSliceRequest,
    Placement, PlaterSession, ProfileSliceRequest,
};
use serde_json::Value;

use super::calibration_temperature_prepare::{Presets, resources};

pub(super) fn request<'a>(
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

pub(super) fn preset_names(presets: &Presets) -> (String, String, String) {
    let selection: Value = serde_json::from_str(&presets.selection).unwrap();
    (
        selection["machine"].as_str().unwrap().to_owned(),
        selection["process"].as_str().unwrap().to_owned(),
        selection["filaments"][0].as_str().unwrap().to_owned(),
    )
}

pub(super) fn tokens(value: &Value) -> BTreeMap<String, Value> {
    value
        .as_object()
        .unwrap()
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

pub(super) fn edit(name: String, values: &Value) -> Option<CalibrationPresetEdit> {
    if values.as_object().is_some_and(|object| object.is_empty()) {
        return None;
    }
    Some(CalibrationPresetEdit {
        name,
        values: tokens(values),
    })
}

pub(super) fn base_edits(
    presets: &Presets,
    printer: &Value,
    process: &Value,
    filament: &Value,
) -> CalibrationPresetEdits {
    let (printer_name, process_name, filament_name) = preset_names(presets);
    CalibrationPresetEdits {
        printer: edit(printer_name, printer),
        process: edit(process_name, process),
        filament: edit(filament_name, filament),
    }
}

pub(super) fn merge_edit(
    base: &Option<CalibrationPresetEdit>,
    calibration: &Option<CalibrationPresetEdit>,
) -> Option<CalibrationPresetEdit> {
    match (base, calibration) {
        (None, None) => None,
        (Some(base), None) => Some(base.clone()),
        (None, Some(calibration)) => Some(calibration.clone()),
        (Some(base), Some(calibration)) => {
            let mut values = base.values.clone();
            values.extend(calibration.values.clone());
            Some(CalibrationPresetEdit {
                name: calibration.name.clone(),
                values,
            })
        }
    }
}

pub(super) fn merge_edits(
    base: &CalibrationPresetEdits,
    calibration: &CalibrationPresetEdits,
) -> CalibrationPresetEdits {
    CalibrationPresetEdits {
        printer: merge_edit(&base.printer, &calibration.printer),
        process: merge_edit(&base.process, &calibration.process),
        filament: merge_edit(&base.filament, &calibration.filament),
    }
}

pub(super) fn combined_overrides(
    printer: &Value,
    process: &Value,
    filament: &Value,
    project: &Value,
) -> Value {
    let mut combined = serde_json::Map::new();
    for part in [printer, process, filament, project] {
        if let Some(object) = part.as_object() {
            combined.extend(object.clone());
        }
    }
    Value::Object(combined)
}

pub(super) fn prime_tower_off(process: Value) -> Value {
    let mut map = process.as_object().cloned().unwrap_or_default();
    map.entry("enable_prime_tower".to_owned())
        .or_insert_with(|| Value::String("0".to_owned()));
    Value::Object(map)
}

pub(super) fn slice_overrides(
    session: &PlaterSession,
    combined: &CalibrationPresetEdits,
    project: &Value,
) -> ConfigOverrides {
    let settings = session.project().settings();
    let mut map = project.as_object().cloned().unwrap_or_default();
    map.insert(
        "filament_colour".to_owned(),
        serde_json::to_value(&settings.filament.gcode.filament_colour.0).unwrap(),
    );
    map.insert(
        "filament_multi_colour".to_owned(),
        serde_json::to_value(&settings.project.preset.filament_multi_colour.0).unwrap(),
    );
    let raw = ConfigOverrides::from_json(Value::Object(map).to_string().as_bytes()).unwrap();
    combined.with_overrides(raw).unwrap()
}

#[cfg(target_os = "linux")]
pub(super) fn first_available_processor() -> usize {
    super::native_affinity_tests::first_processor()
}

#[cfg(not(target_os = "linux"))]
pub(super) fn first_available_processor() -> usize {
    0
}

pub(super) struct ProbeCase<'a> {
    pub mode: &'a str,
    pub args: &'a [&'a str],
    pub extra: &'a [&'a str],
    pub overrides: &'a Value,
}

pub(super) fn run_probe(probe: &Path, case: ProbeCase<'_>, root: &Path) -> (Value, Vec<u8>) {
    let ProbeCase {
        mode,
        args,
        extra,
        overrides,
    } = case;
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
    let output = command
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

pub(super) fn check_offsets(session: &PlaterSession, expected: &Value, label: &str) {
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
                (actual_value - expected_value).abs() <= 1e-6,
                "{label}: object {index} offset[{axis}] {actual_value} vs {expected_value}"
            );
        }
    }
}

/// Adapt only the headless probe reference to what the browser window has: the
/// two zero-count AMS tables (`Plater.cpp:1526-1535`, `PresetBundle.cpp:6145`)
/// and, when `window_tower` is set, the plate-2 tower position fitted by
/// `PartPlateList::set_default_wipe_tower_pos_for_plate` (`PartPlate.cpp:6372`).
/// The plate-2 position is `15 mm + brim` on x and `bed depth - margin - brim -
/// tower depth` on y (here 18.1996 / 188.96). Ares' G-code is compared as emitted.
fn normalize_reference_gcode(gcode: &[u8], window_tower: bool) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(gcode.len());
    for line in gcode.split_inclusive(|&byte| byte == b'\n') {
        if line.starts_with(b"; extruder_ams_count = ") {
            normalized.extend_from_slice(b"; extruder_ams_count = 1#0|4#0;1#0|4#0\n");
            continue;
        }
        let replacement = if window_tower {
            match line {
                b"; wipe_tower_x = 15.000\n" => Some(b"; wipe_tower_x = 18.200\n".as_slice()),
                b"; wipe_tower_x = 15\n" => Some(b"; wipe_tower_x = 15,18.1996\n".as_slice()),
                b"; wipe_tower_y = 220.000\n" => Some(b"; wipe_tower_y = 188.960\n".as_slice()),
                b"; wipe_tower_y = 220\n" => Some(b"; wipe_tower_y = 220,188.96\n".as_slice()),
                _ => None,
            }
        } else {
            None
        };
        normalized.extend_from_slice(replacement.unwrap_or(line));
    }
    normalized
}

pub(super) fn compare_pa_gcode(
    expected: &[u8],
    actual: &[u8],
    root: &std::path::Path,
    label: &str,
    window_tower: bool,
) {
    let expected = normalize_reference_gcode(expected, window_tower);
    if let Err(diff) = crate::golden::compare_ordered_bytes_generator_only(&expected, actual) {
        let _ = std::fs::write(root.join("actual.gcode"), actual);
        let _ = std::fs::write(root.join("expected.gcode"), expected);
        panic!("{label}: G-code diff: {diff}\nartifacts: {root:?}");
    }
}

/// Model label IDs come from the ObjectBase allocation counter, which native
/// carries across plater history while Ares fresh model reads allocate no
/// history (docs/architecture/2026-11-11-3mf-instance-label-allocation.md).
/// Keep Ares output as emitted and map only the reference's label IDs by
/// their shared ascending position.
pub(super) fn adapt_reference_label_ids(expected: &[u8], actual: &[u8]) -> Vec<u8> {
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

pub(super) fn compare_gcode(expected: &[u8], actual: &[u8], root: &Path, label: &str) {
    compare_pa_gcode(expected, actual, root, label, false);
}

pub(super) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
