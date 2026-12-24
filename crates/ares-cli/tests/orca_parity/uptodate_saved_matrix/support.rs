use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

use serde_json::{Map, Value, json};

use crate::runner::repo_root;

pub(super) const FIXTURES: &[(&str, &str)] = &[
    (
        "endpoint-contact",
        "tests/parity/acceleration-jerk-variants/endpoint-contact.3mf",
    ),
    (
        "voron-outer1234_5",
        "tests/parity/acceleration-raw-f64/voron-outer1234_5.3mf",
    ),
    (
        "x1c-stock",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
    ),
    (
        "fractional-z-exact",
        "tests/parity/bbl-jerk-tail-precision/fractional-z-exact.3mf",
    ),
    (
        "h2c-0.8-right-tpu",
        "tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf",
    ),
    (
        "core-one-single-pla",
        "tests/parity/flush-volumes-matrix-cli/core-one-single-pla.3mf",
    ),
];

pub(super) fn fixture(name: &str) -> String {
    repo_root()
        .join(FIXTURES.iter().find(|(n, _)| *n == name).unwrap().1)
        .to_str()
        .unwrap()
        .to_owned()
}

pub(super) fn profile(rel: &str) -> String {
    repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(rel)
        .to_str()
        .unwrap()
        .to_owned()
}

fn mod_value(value: &Value, new: &str) -> Value {
    match value {
        Value::Array(items) => Value::Array(vec![json!(new); items.len()]),
        _ => json!(new),
    }
}

pub(super) fn project_config(path: &Path) -> Value {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut file = zip.by_name("Metadata/project_settings.config").unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

pub(super) fn json_diff(left: &Value, right: &Value) -> String {
    let (Some(left), Some(right)) = (left.as_object(), right.as_object()) else {
        return "json differs".to_owned();
    };
    let mut keys: Vec<&String> = left.keys().chain(right.keys()).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        if left.get(key) != right.get(key) {
            return format!(
                "{key}: native={} ares={}",
                left.get(key)
                    .map_or("<missing>".to_owned(), Value::to_string),
                right
                    .get(key)
                    .map_or("<missing>".to_owned(), Value::to_string)
            );
        }
    }
    "json differs".to_owned()
}

pub(super) fn write_mod(out: &Path, input: &Path) {
    let mut archive = zip::ZipArchive::new(fs::File::open(input).unwrap()).unwrap();
    let mut saved: Map<String, Value> = {
        let mut file = archive.by_name("Metadata/project_settings.config").unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let count = saved
        .get("filament_settings_id")
        .map_or(1, |value| match value {
            Value::Array(items) => items.len(),
            _ => 1,
        });
    let mut columns: Vec<String> = saved
        .get("different_settings_to_system")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_else(|| vec![String::new(); count + 2]);
    columns.resize(count + 2, String::new());
    let mut add = |column: usize, key: &str| {
        let mut keys: Vec<&str> = columns[column]
            .split(';')
            .filter(|k| !k.is_empty())
            .collect();
        if !keys.contains(&key) {
            keys.push(key);
        }
        columns[column] = keys.join(";");
    };
    let (key, new) = ("outer_wall_speed", "33");
    if let Some(value) = saved.get_mut(key) {
        *value = mod_value(value, new);
        add(0, key);
    }
    for (key, new) in [
        ("fan_max_speed", "61"),
        ("filament_end_gcode", "; user end"),
    ] {
        if let Some(value) = saved.get_mut(key) {
            *value = mod_value(value, new);
            for column in 1..=count {
                add(column, key);
            }
        }
    }
    for (key, new) in [
        ("retraction_length", "0.55"),
        ("machine_start_gcode", "; user\nG28"),
    ] {
        if let Some(value) = saved.get_mut(key) {
            *value = mod_value(value, new);
            add(count + 1, key);
        }
    }
    saved.insert(
        "different_settings_to_system".to_owned(),
        Value::Array(columns.into_iter().map(Value::String).collect()),
    );
    let mut output = zip::ZipWriter::new(fs::File::create(out).unwrap());
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            output
                .start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&saved).unwrap())
                .unwrap();
        } else {
            let options = zip::write::SimpleFileOptions::default();
            output.start_file(file.name(), options).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            output.write_all(&bytes).unwrap();
        }
    }
    output.finish().unwrap();
}

pub(super) fn compare_output(action: &str, native_cwd: &Path, ares_cwd: &Path) -> Option<String> {
    match action {
        "slice" => {
            let n = crate::load_settings_cli::banner_normalized(
                &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
            );
            let a = crate::load_settings_cli::banner_normalized(
                &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
            );
            (n != a).then(|| format!("gcode differs ({} vs {} bytes)", n.len(), a.len()))
        }
        "export-3mf" => {
            let n = project_config(&native_cwd.join("out/model.3mf"));
            let a = project_config(&ares_cwd.join("out/model.3mf"));
            (n != a).then(|| json_diff(&n, &a))
        }
        _ => {
            let n: Value =
                serde_json::from_slice(&fs::read(native_cwd.join("out/settings.json")).unwrap())
                    .unwrap();
            let a: Value =
                serde_json::from_slice(&fs::read(ares_cwd.join("out/settings.json")).unwrap())
                    .unwrap();
            (n != a).then(|| json_diff(&n, &a))
        }
    }
}
