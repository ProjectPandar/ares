use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use ares_core::{PresetCatalogHandle, option_definition, option_metadata};
use serde_json::{Map, Value, json};

pub(super) fn probe_bin() -> Option<PathBuf> {
    crate::native_environment::binary("ARES_ORCA_PRESET_EDITOR_PROBE_BIN")
}

pub(super) fn run_probe(bin: &Path, input: &Value) -> Value {
    let root = crate::artifacts::root_from_env().unwrap();
    let dir = tempfile::Builder::new()
        .prefix("preset-editor-probe-")
        .tempdir_in(root)
        .unwrap();
    let path = dir.path().join("input.json");
    fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
    let output = Command::new(bin).arg(&path).output().unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|line| !line.is_empty())
        .unwrap_or("");
    serde_json::from_str(line)
        .unwrap_or_else(|error| panic!("probe stdout is not JSON ({error}): {stdout:?}"))
}

pub(super) fn vendor_envelope(root: &Path, id: &str) -> Value {
    let index: Value =
        serde_json::from_slice(&fs::read(root.join(format!("{id}.json"))).unwrap()).unwrap();
    let mut files = Map::new();
    for list in [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ] {
        for entry in index[list].as_array().into_iter().flatten() {
            let sub_path = entry["sub_path"].as_str().unwrap();
            let path = root.join(id).join(sub_path);
            if path.is_file() {
                files.insert(
                    sub_path.to_owned(),
                    serde_json::from_slice(&fs::read(path).unwrap()).unwrap(),
                );
            }
        }
    }
    json!({"id": id, "index": index, "files": files})
}

pub(super) fn real_catalog() -> String {
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let vendors: Vec<Value> = ["OrcaFilamentLibrary", "BBL", "Creality", "Prusa"]
        .into_iter()
        .map(|id| vendor_envelope(&root, id))
        .collect();
    json!({"vendors": vendors, "imports": []}).to_string()
}

pub(super) struct Rng(pub(super) u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick(&mut self, len: usize) -> usize {
        (self.next() as usize) % len
    }
}

pub(super) fn tokens(value: &Value) -> Vec<String> {
    match value {
        Value::Array(values) => values
            .iter()
            .map(|value| value.as_str().unwrap_or_default().to_owned())
            .collect(),
        Value::String(value) => vec![value.clone()],
        Value::Null => vec!["nil".to_owned()],
        other => vec![other.to_string()],
    }
}

pub(super) fn mutate(
    kind: ares_core::OptionValueKind,
    old: &str,
    enum_values: &[&str],
    rng: &mut Rng,
) -> String {
    use ares_core::OptionValueKind as K;
    match kind {
        K::Bool | K::Bools | K::BoolsNullable => {
            if old == "1" {
                "0".to_owned()
            } else {
                "1".to_owned()
            }
        }
        K::Int | K::Ints | K::IntsNullable => {
            let value = old.parse::<i64>().unwrap_or(0);
            (value + 1 + rng.pick(3) as i64).to_string()
        }
        K::Enum | K::Enums | K::EnumsNullable => enum_values
            .iter()
            .find(|value| **value != old)
            .map(|value| (*value).to_owned())
            .unwrap_or_else(|| old.to_owned()),
        K::String | K::Strings => format!("probe-{}", rng.pick(9)),
        _ => {
            let percent = old.ends_with('%');
            let number = old.trim_end_matches('%').parse::<f64>().unwrap_or(1.0);
            let next = number + 1.0 + rng.pick(3) as f64;
            if percent {
                format!("{next}%")
            } else {
                next.to_string()
            }
        }
    }
}

pub(super) fn random_edit(
    config: &Value,
    kind: ares_core::ProfileKind,
    rng: &mut Rng,
) -> (String, Value, Value) {
    use ares_core::OptionValueKind as K;
    let map = config.as_object().unwrap();
    let skip = [
        "inherits",
        "print_settings_id",
        "filament_settings_id",
        "printer_settings_id",
        "print_extruder_id",
        "print_extruder_variant",
        "printer_extruder_id",
        "printer_extruder_variant",
        "filament_extruder_variant",
        "compatible_printers",
        "compatible_prints",
        "printable_area",
        "bed_exclude_area",
        "thumbnails",
        "wrapping_exclude_area",
    ];
    let candidates: Vec<(&String, ares_core::OptionValueKind)> = map
        .iter()
        .filter_map(|(key, value)| {
            if skip.contains(&key.as_str()) || value.is_null() {
                return None;
            }
            let definition = option_definition(key)?;
            let supported = matches!(
                definition.kind,
                K::Float
                    | K::Percent
                    | K::FloatOrPercent
                    | K::Int
                    | K::Bool
                    | K::Enum
                    | K::String
                    | K::Floats
                    | K::FloatsNullable
                    | K::Percents
                    | K::PercentsNullable
                    | K::Ints
                    | K::IntsNullable
                    | K::Bools
                    | K::BoolsNullable
                    | K::Enums
                    | K::EnumsNullable
                    | K::Strings
                    | K::FloatsOrPercents
            );
            supported.then_some((key, definition.kind))
        })
        .collect();
    let (key, value_kind) = candidates[rng.pick(candidates.len())];
    let metadata = option_metadata(key).unwrap();
    let mut current = tokens(&map[key]);
    let scalar = matches!(
        value_kind,
        K::Float | K::Percent | K::FloatOrPercent | K::Int | K::Bool | K::Enum | K::String
    );
    let mode = rng.pick(if metadata.nullable { 3 } else { 2 });
    if mode == 2 && !current.is_empty() {
        let at = rng.pick(current.len());
        current[at] = "nil".to_owned();
    } else if mode == 1 || current.is_empty() {
        let old = current.last().cloned().unwrap_or_else(|| {
            if matches!(value_kind, K::Int | K::Ints | K::IntsNullable) {
                "1".to_owned()
            } else if matches!(value_kind, K::Bool | K::Bools | K::BoolsNullable) {
                "1".to_owned()
            } else {
                "1".to_owned()
            }
        });
        let next = mutate(value_kind, &old, metadata.enum_values, rng);
        if scalar {
            current = vec![next];
        } else {
            current.push(next);
        }
    } else {
        let at = rng.pick(current.len());
        current[at] = mutate(value_kind, &current[at], metadata.enum_values, rng);
    }
    let value = if scalar {
        Value::String(current[0].clone())
    } else {
        Value::Array(current.iter().cloned().map(Value::String).collect())
    };
    let _ = kind;
    let override_json = if scalar { value.clone() } else { value.clone() };
    let mut edited = map.clone();
    edited.insert(key.clone(), value);
    (key.clone(), override_json, Value::Object(edited))
}

pub(super) fn real_presets(
    handle: &PresetCatalogHandle,
    catalog_json: &str,
) -> Vec<(String, String)> {
    let mut result = Vec::new();
    for printer in [
        "Bambu Lab H2D 0.4 nozzle",
        "Creality Ender-3 0.4 nozzle",
        "Prusa MK4 0.4 nozzle",
    ] {
        let filtered =
            serde_json::to_value(handle.filter_compatible(printer, None).unwrap()).unwrap();
        let process = filtered["processes"][0].as_str().unwrap().to_owned();
        let filament = filtered["filaments"][0].as_str().unwrap().to_owned();
        result.push(("machine".to_owned(), printer.to_owned()));
        result.push(("process".to_owned(), process));
        result.push(("filament".to_owned(), filament));
    }
    let _ = catalog_json;
    result
}

pub(super) fn synthetic_catalog() -> Value {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Sys Proc", "print_settings_id": "Sys Proc", "version": "2.5.5.0", "from": "system", "layer_height": "0.2"},
        {"type": "process", "name": "User Proc", "print_settings_id": "User Proc", "version": "2.5.5.0", "from": "User", "inherits": "Sys Proc", "wall_loops": "3"},
        {"type": "process", "name": "Alias Proc", "print_settings_id": "Alias Proc", "version": "2.5.5.0", "from": "system", "alias": "Alias Name", "layer_height": "0.3"},
        {"type": "process", "name": "Incompat Proc", "print_settings_id": "Incompat Proc", "version": "2.5.5.0", "from": "User", "inherits": "", "compatible": "false"},
        {"type": "process", "name": "Hidden Alias Source", "print_settings_id": "Hidden Alias Source", "version": "2.5.5.0", "from": "system", "alias": "Hidden Alias", "compatible": "false"}
    ]}]})
}
