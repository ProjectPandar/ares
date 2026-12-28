use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::config_rules::{ConfigRuleCallKind, ConfigRuleOutcome};
use ares_core::{DynamicPrintConfig, print_fff_rules};
use serde_json::{Value, json};

use crate::cases::Case;
use crate::tokens::mode_token;

const CHUNK: usize = 500;

pub fn find_probe() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("ARES_CONFIG_RULES_PROBE")
        && !path.is_empty()
    {
        return Some(PathBuf::from(path));
    }
    let candidate =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/config-rules-probe/config-probe");
    candidate.exists().then_some(candidate)
}

fn page_token(page: ares_core::config_rules::ConfigRulePage) -> &'static str {
    use ares_core::config_rules::ConfigRulePage as P;
    match page {
        P::Global => "global",
        P::Plate => "plate",
        P::Object => "object",
        P::Part => "part",
        P::HeightRange => "height_range",
    }
}

fn case_json(case: &Case) -> Value {
    let printer = &case.facts.printer;
    let printer_json = json!({
        "gcode_flavor": serde_json::to_value(printer.gcode_flavor).unwrap(),
        "belt_printer": printer.belt_printer,
        "belt_slice_rotation": serde_json::to_value(printer.belt_slice_rotation).unwrap(),
        "belt_slice_rotation_angle": printer.belt_slice_rotation_angle,
        "machine_max_junction_deviation": [printer.machine_max_junction_deviation],
        "single_extruder_multi_material": printer.single_extruder_multi_material,
        "wipe_tower_type": serde_json::to_value(printer.wipe_tower_type).unwrap(),
        "enable_belt_purge_tower": printer.enable_belt_purge_tower,
        "purge_in_prime_tower": printer.purge_in_prime_tower,
    });
    let config: serde_json::Map<String, Value> = case
        .config
        .iter()
        .map(|(key, value)| (key.to_string(), Value::String(value.clone())))
        .collect();
    json!({
        "call": "toggle_print_fff_options",
        "config": config,
        "printer": printer_json,
        "support_wrapping_detection": printer.support_wrapping_detection,
        "page_kind": page_token(case.facts.page),
        "mode": mode_token(case.facts.mode),
        "variant_index": case.facts.variant_index,
        "is_bbl": case.facts.is_bbl_printer,
        "filament_count": 1,
        "filament_types": ["PLA"],
    })
}

fn rust_outcome(case: &Case) -> Result<ConfigRuleOutcome, String> {
    let mut config = DynamicPrintConfig::full_print_config();
    for (key, value) in &case.config {
        config
            .set_deserialize_strict(key, value)
            .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
    }
    Ok(print_fff_rules(&mut config, &case.facts))
}

fn compare(_case: &Case, outcome: &ConfigRuleOutcome, probe: &Value) -> Result<(), String> {
    if let Some(error) = probe.get("error") {
        return Err(format!("probe error: {error}"));
    }
    let probe_calls = probe["calls"]
        .as_array()
        .ok_or_else(|| "probe result has no calls array".to_owned())?;
    if probe_calls.len() != outcome.calls.len() {
        return Err(format!(
            "call count: probe {} vs rust {}",
            probe_calls.len(),
            outcome.calls.len()
        ));
    }
    for (index, (expected, actual)) in outcome.calls.iter().zip(probe_calls).enumerate() {
        let kind = match expected.kind {
            ConfigRuleCallKind::Field => "field",
            ConfigRuleCallKind::Line => "line",
            ConfigRuleCallKind::Label => "label",
        };
        if actual["call"] != kind
            || actual["key"] != expected.key
            || actual["index"].as_i64() != Some(expected.index as i64)
        {
            return Err(format!(
                "call {index}: probe {} vs rust key={} kind={} index={}",
                actual, expected.key, kind, expected.index
            ));
        }
        if expected.kind == ConfigRuleCallKind::Label {
            if actual["label"] != expected.label {
                return Err(format!(
                    "call {index} label: probe {} vs rust {}",
                    actual["label"], expected.label
                ));
            }
        } else {
            if actual["enabled"].as_bool() != expected.enabled
                || actual["reason"] != expected.reason
            {
                return Err(format!(
                    "call {index} ({kind} {}): probe enabled={} reason={} vs rust enabled={:?} reason={:?}",
                    expected.key,
                    actual["enabled"],
                    actual["reason"],
                    expected.enabled,
                    expected.reason
                ));
            }
        }
    }
    let mut rust_changes = BTreeMap::new();
    for change in &outcome.changes {
        rust_changes.insert(change.key, change.value.as_str());
    }
    let probe_changes = probe["changed"]
        .as_object()
        .ok_or_else(|| "probe result has no changed object".to_owned())?;
    if probe_changes.len() != rust_changes.len() {
        return Err(format!(
            "changed keys: probe {:?} vs rust {:?}",
            probe_changes, rust_changes
        ));
    }
    for (key, value) in &rust_changes {
        if probe_changes.get(*key).and_then(Value::as_str) != Some(*value) {
            return Err(format!(
                "changed {key}: probe {:?} vs rust {value:?}",
                probe_changes.get(*key)
            ));
        }
    }
    if !probe["changed_app_config"]
        .as_object()
        .is_some_and(|map| map.is_empty())
    {
        return Err(format!(
            "unexpected app_config changes: {}",
            probe["changed_app_config"]
        ));
    }
    Ok(())
}

fn run_chunk(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let input = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
    {
        let mut writer = std::io::BufWriter::new(input.as_file());
        for case in cases {
            serde_json::to_writer(&mut writer, &case_json(case))
                .map_err(|error| error.to_string())?;
            writer.write_all(b"\n").map_err(|error| error.to_string())?;
        }
        writer.flush().map_err(|error| error.to_string())?;
    }
    let output = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
    let status = Command::new(probe)
        .stdin(File::open(input.path()).map_err(|error| error.to_string())?)
        .stdout(
            output
                .as_file()
                .try_clone()
                .map_err(|error| error.to_string())?,
        )
        .stderr(std::process::Stdio::inherit())
        .status()
        .map_err(|error| format!("spawn probe: {error}"))?;
    if !status.success() {
        return Err(format!("probe exited with {status}"));
    }
    let reader = BufReader::new(File::open(output.path()).map_err(|error| error.to_string())?);
    let mut outputs = reader.lines();
    let mut errors = Vec::new();
    for case in cases {
        let line = outputs
            .next()
            .ok_or_else(|| format!("probe output ended before {}", case.label))?
            .map_err(|error| error.to_string())?;
        let probe: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        let outcome = match rust_outcome(case) {
            Ok(outcome) => outcome,
            Err(error) => {
                errors.push(format!(
                    "{}: {error}; case config {:?} facts {:?}",
                    case.label, case.config, case.facts
                ));
                continue;
            }
        };
        if let Err(error) = compare(case, &outcome, &probe) {
            let brief = error
                .split("\n  probe=")
                .next()
                .unwrap_or(&error)
                .to_owned();
            errors.push(format!(
                "{}: {brief}\n  config={:?}\n  facts={:?}",
                case.label, case.config, case.facts
            ));
        }
    }
    if outputs.next().is_some() {
        return Err("probe emitted more lines than cases".to_owned());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        let total = errors.len();
        errors.truncate(12);
        if total > 12 {
            errors.push(format!("... {} more mismatches in this chunk", total - 12));
        }
        Err(errors.join("\n"))
    }
}

pub fn check_cases(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let mut errors = Vec::new();
    for (chunk_index, chunk) in cases.chunks(CHUNK).enumerate() {
        if let Err(error) = run_chunk(probe, chunk) {
            errors.push(format!("chunk {chunk_index}: {error}"));
            if errors.len() >= 4 {
                break;
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
