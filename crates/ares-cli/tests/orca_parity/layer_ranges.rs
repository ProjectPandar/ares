//! Height range edits against the real-source probe cut from v2.5.5
//! `GUI_ObjectList.cpp` and `GUI_ObjectLayers.cpp` (`tools/chain-probe/layer-ranges.*`).
#![allow(clippy::excessive_nesting)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use ares_core::{
    LayerConfigRange, LayerRangeBoundSide, PlaterSession, edit_layer_range_bound,
    parse_layer_range_bound,
};
use serde_json::{Value, json};

#[path = "layer_ranges/sequences.rs"]
mod sequences;

use sequences::sequences;

const FIXTURE: &[u8] = include_bytes!("../../../../tests/parity/object-layer-ranges/baseline.3mf");

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn fixture(sequence: &Value) -> Vec<u8> {
    let printer = &sequence["printer"];
    let ranges = sequence["ranges"].as_array().unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        if entry.name() == "Metadata/layer_config_ranges.xml" {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for key in ["min_layer_height", "max_layer_height", "nozzle_diameter"] {
                settings[key] = json!(
                    printer[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|value| value.to_string())
                        .collect::<Vec<_>>()
                );
            }
            settings["layer_height"] = json!(
                sequence
                    .get("global_layer_height")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.2)
                    .to_string()
            );
            settings["enable_mixed_color_sublayer"] = json!(if sequence
                .get("enable_mixed_color_sublayer")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                "1"
            } else {
                "0"
            });
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    if !ranges.is_empty() {
        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n <object id=\"1\">",
        );
        for range in ranges {
            let min = range["min"].as_f64().unwrap();
            let max = range["max"].as_f64().unwrap();
            xml.push_str(&format!("\n  <range min_z=\"{min}\" max_z=\"{max}\">"));
            for (key, value) in range["options"].as_object().unwrap() {
                let value = value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string());
                xml.push_str(&format!(
                    "\n   <option opt_key=\"{}\">{}</option>",
                    xml_escape(key),
                    xml_escape(&value)
                ));
            }
            xml.push_str("\n  </range>");
        }
        xml.push_str("\n </object>\n</objects>\n");
        writer
            .start_file(
                "Metadata/layer_config_ranges.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn number(map: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    map.get(key)?.parse().ok()
}

fn options_match(probe: &Value, range: &LayerConfigRange) -> bool {
    let probe = probe.as_object().unwrap();
    let ares = range.option_tokens().unwrap();
    if probe.len() != ares.len() {
        return false;
    }
    for (key, value) in probe {
        let Some(ares_value) = ares.get(key) else {
            return false;
        };
        if key == "layer_height" || key == "extruder" {
            let Some(probe_value) = value
                .as_str()
                .and_then(|text| text.parse::<f64>().ok())
                .or_else(|| value.as_f64())
            else {
                return false;
            };
            let Some(ares_value) = number(&ares, key) else {
                return false;
            };
            if (probe_value - ares_value).abs() > 1e-9 {
                return false;
            }
        } else if value.as_str() != Some(ares_value.as_str()) {
            return false;
        }
    }
    true
}

fn ranges_match(probe: &Value, ranges: &[LayerConfigRange]) -> bool {
    let probe = probe.as_array().unwrap();
    if probe.len() != ranges.len() {
        return false;
    }
    probe.iter().zip(ranges).all(|(expected, actual)| {
        (expected["min"].as_f64().unwrap() - actual.min_z()).abs() < 1e-9
            && (expected["max"].as_f64().unwrap() - actual.max_z()).abs() < 1e-9
            && options_match(&expected["options"], actual)
    })
}

fn value_range(value: &Value) -> (f64, f64) {
    (
        value["range"][0].as_f64().unwrap(),
        value["range"][1].as_f64().unwrap(),
    )
}

fn probe_sequences(probe: &std::path::Path, sequences: &[Value]) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.json");
    let output = dir.path().join("out.json");
    std::fs::write(
        &input,
        serde_json::to_vec(&json!({ "sequences": sequences })).unwrap(),
    )
    .unwrap();
    let status = std::process::Command::new(probe)
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "probe failed with {status}");
    serde_json::from_slice::<Value>(&std::fs::read(output).unwrap()).unwrap()["sequences"]
        .as_array()
        .unwrap()
        .clone()
}

fn apply_sequence(sequence: &Value, result: &Value) -> Result<(), String> {
    let mut session =
        PlaterSession::load(fixture(sequence)).map_err(|error| format!("load: {error}"))?;
    if let Some(layer_height) = sequence.get("object_layer_height").and_then(Value::as_f64) {
        session
            .set_object_option(0, "layer_height", Some(&layer_height.to_string()))
            .map_err(|error| format!("set object layer height: {error}"))?;
    }
    if !ranges_match(
        &result["initial_ranges"],
        session.project().objects()[0].layer_config_ranges(),
    ) {
        return Err(format!(
            "initial ranges differ: probe={} ares={:?}",
            result["initial_ranges"],
            session.project().objects()[0]
                .layer_config_ranges()
                .iter()
                .map(|range| (range.min_z(), range.max_z()))
                .collect::<Vec<_>>()
        ));
    }
    for (index, op) in sequence["ops"].as_array().unwrap().iter().enumerate() {
        let observed = &result["results"][index];
        let kind = op["op"].as_str().unwrap();
        match kind {
            "layers_editing" => {
                session
                    .layers_editing(0)
                    .map_err(|error| format!("op {index} layers_editing: {error}"))?;
            }
            "edit_bounds" => {
                let (min, max) = value_range(op);
                let next = (
                    op["new"][0].as_f64().unwrap(),
                    op["new"][1].as_f64().unwrap(),
                );
                let actual = session
                    .edit_layer_range_bounds(0, (min, max), next)
                    .map_err(|error| format!("op {index} edit_bounds: {error}"))?;
                if actual != observed["result"].as_bool().unwrap() {
                    return Err(format!(
                        "op {index} edit_bounds result {actual} != {observed}"
                    ));
                }
            }
            "add_after_current" => {
                let (min, max) = value_range(op);
                session
                    .add_layer_range_after_current(0, (min, max))
                    .map_err(|error| format!("op {index} add_after_current: {error}"))?;
            }
            "delete" => {
                let (min, max) = value_range(op);
                session
                    .delete_layer_range(0, (min, max))
                    .map_err(|error| format!("op {index} delete: {error}"))?;
            }
            "delete_all" => {
                session
                    .delete_all_layer_ranges(0)
                    .map_err(|error| format!("op {index} delete_all: {error}"))?;
            }
            "can_add" => {
                if observed["result"].as_str() != Some("") {
                    return Err(format!("op {index} can_add tooltip {observed}"));
                }
            }
            "copy" => {
                let selection = op
                    .get("selection")
                    .and_then(Value::as_str)
                    .unwrap_or("root");
                if selection == "root" {
                    session
                        .copy_layer_ranges(0, None)
                        .map_err(|error| format!("op {index} copy: {error}"))?;
                } else {
                    let range = [value_range(op)];
                    session
                        .copy_layer_ranges(0, Some(&range))
                        .map_err(|error| format!("op {index} copy: {error}"))?;
                }
            }
            "paste" => {
                session
                    .paste_layer_ranges(0)
                    .map_err(|error| format!("op {index} paste: {error}"))?;
            }
            "parse" => {
                let text = op["text"].as_str().unwrap();
                let parsed = parse_layer_range_bound(text);
                let errors = observed["errors"].as_array().unwrap();
                if errors.is_empty() {
                    let actual =
                        parsed.map_err(|error| format!("op {index} parse {text:?}: {error}"))?;
                    if (actual - observed["value"].as_f64().unwrap()).abs() > 1e-9 {
                        return Err(format!("op {index} parse {text:?}: {actual} != {observed}"));
                    }
                } else if parsed.is_ok() {
                    return Err(format!("op {index} parse {text:?} should fail: {observed}"));
                }
            }
            other => panic!("unknown probe op {other}"),
        }
        if !ranges_match(
            &observed["ranges"],
            session.project().objects()[0].layer_config_ranges(),
        ) {
            return Err(format!(
                "after op {index} {kind} ({op}): probe={} ares={:?}",
                observed["ranges"],
                session.project().objects()[0]
                    .layer_config_ranges()
                    .iter()
                    .map(|range| (range.min_z(), range.max_z(), range.option_tokens().unwrap()))
                    .collect::<Vec<_>>()
            ));
        }
    }
    Ok(())
}

#[test]
fn height_range_edits_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_LAYER_RANGES_BIN") else {
        return;
    };
    let sequences = sequences();
    let results = probe_sequences(&probe, &sequences);
    assert_eq!(sequences.len(), results.len());
    let mut failures = Vec::new();
    for (index, (sequence, result)) in sequences.iter().zip(&results).enumerate() {
        if let Err(error) = apply_sequence(sequence, result) {
            failures.push(format!(
                "sequence {index} ({}): {error}",
                sequence
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("random")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn bounds_rule_and_invalid_object_refusals() {
    assert_eq!(
        edit_layer_range_bound((0.0, 2.0), LayerRangeBoundSide::Min, 0.0),
        None
    );
    assert_eq!(
        edit_layer_range_bound((0.0, 2.0), LayerRangeBoundSide::Min, 3.0),
        Some((3.0, 3.5))
    );
    assert_eq!(
        edit_layer_range_bound((0.0, 2.0), LayerRangeBoundSide::Max, 1.5),
        Some((0.0, 1.5))
    );
    assert_eq!(
        edit_layer_range_bound((0.0, 2.0), LayerRangeBoundSide::Max, -1.0),
        None
    );
    assert_eq!(
        edit_layer_range_bound((0.0, 2.0), LayerRangeBoundSide::Max, 2.0),
        None
    );
    let mut session = PlaterSession::load(FIXTURE.to_vec()).unwrap();
    assert!(
        session
            .add_layer_range_after_current(99, (0.0, 2.0))
            .is_err()
    );
    assert!(
        session
            .set_layer_range_option(99, (0.0, 2.0), "layer_height", Some("0.1"))
            .is_err()
    );
}
