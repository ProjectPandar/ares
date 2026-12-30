//! Real-catalog fixtures for the published overlay comparison.

use std::fs;
use std::path::PathBuf;

use ares_core::{ConfigOverrides, PresetCatalogHandle, ProfileKind};
use serde_json::{Value, json};

pub(super) const CREALITY: (&str, &str) = (
    "Creality Ender-3 0.4 nozzle",
    "0.20mm Standard @Creality Ender3 0.4",
);
pub(super) const A1: (&str, &str) = ("Bambu Lab A1 0.4 nozzle", "0.20mm Standard @BBL A1");
pub(super) const H2D: (&str, &str) = ("Bambu Lab H2D 0.4 nozzle", "0.20mm Standard @BBL H2D");

pub(super) struct Fixture {
    pub data_dir: String,
    pub handle: PresetCatalogHandle,
    pub printer: String,
    pub process: String,
    pub slots: Vec<String>,
    pub project: Value,
    pub process_config: ConfigOverrides,
    pub printer_config: ConfigOverrides,
    pub selection: Value,
    pub extra_filaments: Vec<Value>,
}

fn catalog_path() -> Option<PathBuf> {
    let value = crate::native_environment::value("ARES_PARITY_PROJECT_PRESET_CATALOG")?;
    Some(PathBuf::from(value))
}

fn record(name: &str, config: Value) -> Value {
    json!({
        "name": name,
        "version": "0.0.0.0",
        "default": false,
        "system": false,
        "external": false,
        "project_local": false,
        "visible": true,
        "dirty": false,
        "filament_id": "",
        "config": config
    })
}

fn default_record(kind: &str) -> Value {
    json!({
        "name": format!("Default {kind}"),
        "version": "0.0.0.0",
        "default": true,
        "system": false,
        "external": false,
        "project_local": false,
        "visible": false,
        "dirty": false,
        "filament_id": "",
        "config": {}
    })
}

fn collection(selected: Value, edited: Value, records: Vec<Value>) -> Value {
    json!({
        "outcome": "existing_clean",
        "selected": selected,
        "edited": edited,
        "dirty": false,
        "modified": false,
        "dirty_options": [],
        "records": records
    })
}

fn selection(process: &str, printer: &str, slot0: &str, slot0_config: Value) -> Value {
    let process_record = record(process, json!({}));
    let printer_record = record(printer, json!({}));
    let filament_default = default_record("Filament");
    let filament = record(slot0, slot0_config);
    let mut records = vec![filament_default.clone()];
    records.push(filament.clone());
    let process_default = default_record("Process");
    let printer_default = default_record("Printer");
    json!({
        "process": collection(process_record.clone(), process_record.clone(), vec![process_default, process_record]),
        "printer": collection(printer_record.clone(), printer_record.clone(), vec![printer_default, printer_record]),
        "filament": collection(filament.clone(), filament.clone(), records)
    })
}

fn first_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .first()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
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
            .map(|record| {
                let mut profile = record.clone();
                let visible = profile
                    .get("visible")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                profile["type"] = json!("filament");
                profile["from"] = json!("user");
                profile["version"] = json!("02.05.00.00");
                profile["instantiation"] = json!(if visible { "true" } else { "false" });
                if profile.get("config").is_some() {
                    let config = profile["config"].clone();
                    let object = profile.as_object_mut().unwrap();
                    object.remove("config");
                    object.remove("visible");
                    for (key, value) in config.as_object().unwrap() {
                        object.insert(key.clone(), value.clone());
                    }
                }
                profile
            })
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
    let handle = PresetCatalogHandle::from_json(&catalog_json).ok()?;
    let data_dir = path.parent()?.join("native").display().to_string();
    let machine = handle
        .preset_config_json(ProfileKind::Machine, &[printer.to_owned()])
        .ok()?;
    let machine = machine[0].clone();
    let nozzles = machine["nozzle_diameter"]
        .as_array()
        .map_or(1, Vec::len)
        .max(1);
    let slot_names = slots
        .iter()
        .map(|slot| (*slot).to_owned())
        .collect::<Vec<_>>();
    let filament_values = handle
        .preset_config_json(ProfileKind::Filament, &slot_names)
        .ok()?;
    let slot_configs = filament_values.as_array().cloned().unwrap_or_default();
    let mut colours = Vec::new();
    let mut types = Vec::new();
    let mut vendors = Vec::new();
    let mut diameters = Vec::new();
    let mut variants = Vec::new();
    let mut maps = Vec::new();
    let mut volumes = Vec::new();
    for config in &slot_configs {
        let colour = first_string(&config["filament_colour"]);
        colours.push(if colour.is_empty() {
            "#F2754E".to_owned()
        } else {
            colour
        });
        types.push(first_string(&config["filament_type"]));
        vendors.push(first_string(&config["filament_vendor"]));
        diameters.push(first_string(&config["filament_diameter"]));
        let variant = first_string(&config["filament_extruder_variant"]);
        variants.push(if variant.is_empty() {
            "Direct Drive Standard".to_owned()
        } else {
            variant
        });
        let map = first_string(&config["filament_map"]);
        maps.push(if map.is_empty() { "1".to_owned() } else { map });
        let volume = first_string(&config["filament_volume_map"]);
        volumes.push(if volume.is_empty() {
            "0".to_owned()
        } else {
            volume
        });
    }
    let self_index = (1..=slot_names.len())
        .map(|index| index.to_string())
        .collect::<Vec<_>>();
    let mut multi = colours.clone();
    if multi.is_empty() {
        multi.push(String::new());
    }
    let flush_matrix = vec!["0".to_owned(); slot_names.len() * slot_names.len() * nozzles];
    let flush_vector = vec!["140".to_owned(); 2 * slot_names.len()];
    let flush_multiplier = vec!["0.3".to_owned(); nozzles];
    let mut nozzle_volume = machine["nozzle_volume_type"].clone();
    if !nozzle_volume.is_array() {
        nozzle_volume = json!(vec!["Standard"; nozzles]);
    }
    let project = json!({
        "filament_settings_id": slot_names,
        "filament_colour": colours,
        "filament_multi_colour": multi,
        "filament_colour_type": vec!["1"; slot_names.len()],
        "filament_type": types,
        "filament_vendor": vendors,
        "filament_ids": vec![""; slot_names.len()],
        "filament_diameter": diameters,
        "filament_self_index": self_index,
        "filament_extruder_variant": variants,
        "filament_map": maps,
        "filament_nozzle_map": vec!["1"; slot_names.len()],
        "filament_volume_map": volumes,
        "filament_is_mixed": vec!["0"; slot_names.len()],
        "filament_mixed_components": vec![""; slot_names.len()],
        "filament_mixed_sublayer_ratios": vec![""; slot_names.len()],
        "filament_mixed_gradient": vec!["0"; slot_names.len()],
        "filament_mixed_gradient_range": vec![""; slot_names.len()],
        "filament_mixed_gradient_curve": vec![""; slot_names.len()],
        "filament_mixed_gradient_per_part": vec!["0"; slot_names.len()],
        "nozzle_volume_type": nozzle_volume,
        "flush_multiplier": flush_multiplier,
        "flush_volumes_vector": flush_vector,
        "flush_volumes_matrix": flush_matrix,
        "wipe_tower_x": ["15"],
        "wipe_tower_y": ["220"],
        "wipe_tower_rotation_angle": "0"
    });
    let slot0_config = slot_configs.first().cloned().unwrap_or_else(|| json!({}));
    let selection = selection(
        process,
        printer,
        slots.first().copied().unwrap_or(""),
        slot0_config,
    );
    let process_config = handle
        .preset_config_overrides(ProfileKind::Process, &[process.to_owned()])
        .ok()?
        .into_iter()
        .next()?;
    let printer_config = handle
        .preset_config_overrides(ProfileKind::Machine, &[printer.to_owned()])
        .ok()?
        .into_iter()
        .next()?;
    Some(Fixture {
        data_dir,
        handle,
        printer: printer.to_owned(),
        process: process.to_owned(),
        slots: slot_names,
        project,
        process_config,
        printer_config,
        selection,
        extra_filaments,
    })
}
