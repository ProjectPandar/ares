//! Real-catalog fixtures for the published overlay comparison.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

pub(super) const CREALITY: (&str, &str) = (
    "Creality Ender-3 0.4 nozzle",
    "0.20mm Standard @Creality Ender3 0.4",
);
pub(super) const A1: (&str, &str) = ("Bambu Lab A1 0.4 nozzle", "0.20mm Standard @BBL A1");
pub(super) const H2D: (&str, &str) = ("Bambu Lab H2D 0.4 nozzle", "0.20mm Standard @BBL H2D");

pub(super) struct Fixture {
    pub data_dir: String,
    pub catalog_json: String,
    pub printer: String,
    pub process: String,
    pub slots: Vec<String>,
    pub selection_json: String,
    pub printer_variant: Vec<String>,
    pub extra_filaments: Vec<Value>,
    /// AppConfig `filaments` section / expanded visible-name list used by both
    /// the source probe and the Ares overlay.
    pub installed: Vec<String>,
}

fn catalog_path() -> Option<PathBuf> {
    let value = crate::native_environment::value("ARES_PARITY_PROJECT_PRESET_CATALOG")?;
    Some(PathBuf::from(value))
}

fn extra_profile(record: &Value) -> Value {
    let mut profile = record.clone();
    let visible = profile
        .get("visible")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    profile["type"] = json!("filament");
    profile["from"] = json!("user");
    profile["version"] = json!("02.05.00.00");
    profile["instantiation"] = json!(if visible { "true" } else { "false" });
    if let Some(array) = profile.get("renamed_from").and_then(Value::as_array) {
        let joined = array
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(";");
        profile["renamed_from"] = json!(joined);
    }
    let Some(config) = profile.get("config").cloned() else {
        return profile;
    };
    let Some(object) = profile.as_object_mut() else {
        return profile;
    };
    object.remove("config");
    object.remove("visible");
    if let Some(config) = config.as_object() {
        for (key, value) in config {
            object.insert(key.clone(), value.clone());
        }
    }
    profile
}

fn printer_variant(catalog: &Value, printer: &str) -> Option<Vec<String>> {
    for vendor in catalog["vendors"].as_array()? {
        let vendor_id = vendor["id"].as_str()?.to_owned();
        let Some(files) = vendor["files"].as_object() else {
            continue;
        };
        for record in files.values() {
            if record["type"].as_str() == Some("machine")
                && record["name"].as_str() == Some(printer)
            {
                return Some(vec![
                    vendor_id,
                    record["printer_model"].as_str()?.to_owned(),
                    record["printer_variant"].as_str()?.to_owned(),
                ]);
            }
        }
    }
    None
}

pub(super) fn fixture(
    (printer, process): (&str, &str),
    slots: &[&str],
    extra_filaments: Vec<Value>,
) -> Option<Fixture> {
    let path = catalog_path()?;
    let mut catalog_value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
    if !extra_filaments.is_empty() {
        let profiles = extra_filaments
            .iter()
            .map(extra_profile)
            .collect::<Vec<_>>();
        let imports = catalog_value
            .as_object_mut()
            .unwrap()
            .entry("imports")
            .or_insert_with(|| json!([]));
        if let Some(array) = imports.as_array_mut() {
            array.push(json!({"profiles": profiles}));
        }
    }
    let catalog_json = serde_json::to_string(&catalog_value).ok()?;
    let data_dir = path.parent()?.join("native").display().to_string();
    let slot_names = slots
        .iter()
        .map(|slot| (*slot).to_owned())
        .collect::<Vec<_>>();
    let selection_json = json!({
        "machine": printer,
        "process": process,
        "filaments": slot_names
    })
    .to_string();
    let printer_variant = printer_variant(&catalog_value, printer)?;
    Some(Fixture {
        data_dir,
        catalog_json,
        printer: printer.to_owned(),
        process: process.to_owned(),
        installed: slot_names.clone(),
        slots: slot_names,
        selection_json,
        printer_variant,
        extra_filaments,
    })
}
