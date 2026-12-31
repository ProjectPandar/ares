//! Printer/nozzle creation and process template generation from
//! `CreatePresetsDialog.cpp:2364-2449,2497-2547,2808-3029,3312-3483`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::PresetRef;
use super::super::loaded::loaded_catalog;
use super::super::preset_editor::invalid;
use super::super::preset_save::{PresetSaveOptions, preset_save_as_with_options};
use super::{GeneratedPreset, filament_create_id};
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, ProfileKind, SliceError};

fn config_value(value: &RawConfigValue) -> Value {
    match value {
        RawConfigValue::Text(text) => json!(text),
        RawConfigValue::Number(number) => Value::Number(number.clone()),
        RawConfigValue::Flag(flag) => json!(flag),
        RawConfigValue::List(items) => Value::Array(items.iter().map(config_value).collect()),
        RawConfigValue::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), config_value(v)))
                .collect(),
        ),
        RawConfigValue::Null => Value::Null,
    }
}

fn raw_string(value: Option<&RawConfigValue>) -> String {
    match value {
        Some(RawConfigValue::Text(text)) => text.clone(),
        Some(RawConfigValue::List(values)) => values
            .first()
            .and_then(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn remove_special(value: &str) -> String {
    value
        .chars()
        .filter(|character| !['\n', '\t', '\r', '\x0b', '@', ';'].contains(character))
        .collect::<String>()
}

fn ascii_trim(value: &str) -> &str {
    value.trim_matches(|c: char| c.is_ascii_whitespace())
}

fn number(value: &str) -> f64 {
    value.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0)
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PrinterCreateInput {
    pub create_nozzle: bool,
    pub vendor: String,
    pub model: String,
    pub source_printer: String,
    pub nozzle: String,
    pub bed_x: String,
    pub bed_y: String,
    pub origin_x: String,
    pub origin_y: String,
    pub max_height: String,
    #[serde(default)]
    pub bed_custom_model: String,
    #[serde(default)]
    pub bed_custom_texture: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SystemPresetRefusal {
    pub message: String,
    pub preset: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreatePlan {
    pub model_name: String,
    pub nozzle: String,
    pub printer_name: String,
    pub nozzle_diameter: f64,
    pub source_printer: String,
    pub printable_area: Option<Vec<String>>,
    pub printable_height: Option<f64>,
    pub system_preset: Option<SystemPresetRefusal>,
}

pub fn printer_create_plan(
    catalog_json: &str,
    input: &PrinterCreateInput,
) -> Result<PrinterCreatePlan, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let model_name = if input.create_nozzle {
        if input.source_printer.is_empty() {
            return Err(invalid(
                "You have not yet selected the printer to replace the nozzle for; please choose a printer.",
            ));
        }
        let source = super::super::preset_editor::preset_config(
            catalog_json,
            "machine",
            &input.source_printer,
        )?;
        raw_string(source.0.get("printer_model"))
    } else {
        if input.vendor.is_empty() || input.model.is_empty() {
            return Err(invalid(
                "You have not selected the vendor and model or input the custom vendor and model.",
            ));
        }
        let vendor = remove_special(&input.vendor);
        let model = remove_special(&input.model);
        if vendor.is_empty() || model.is_empty() {
            return Err(invalid(
                "There may be escape characters in the custom printer vendor or model. Please delete and re-enter.",
            ));
        }
        let vendor = ascii_trim(&vendor);
        let model = ascii_trim(&model);
        if vendor.is_empty() || model.is_empty() {
            return Err(invalid(
                "All inputs in the custom printer vendor or model are spaces. Please re-enter.",
            ));
        }
        format!("{vendor} {model}")
    };
    let mut printable_area = None;
    let mut printable_height = None;
    if !input.create_nozzle {
        let x = number(&input.bed_x);
        let y = number(&input.bed_y);
        let dx = number(&input.origin_x);
        let dy = number(&input.origin_y);
        if x <= 0.0 || y <= 0.0 || dx >= x || dy >= y {
            return Err(invalid(
                "Please check bed printable shape and origin input.",
            ));
        }
        let (x0, x1, y0, y1) = (-dx, x - dx, -dy, y - dy);
        printable_area = Some(vec![
            format!("{}x{}", format_number(x0), format_number(y0)),
            format!("{}x{}", format_number(x1), format_number(y0)),
            format!("{}x{}", format_number(x1), format_number(y1)),
            format!("{}x{}", format_number(x0), format_number(y1)),
        ]);
        printable_height = Some(number(&input.max_height));
    }
    let mut nozzle = input.nozzle.trim().trim_end_matches(" mm").to_owned();
    nozzle = nozzle.replace(',', ".");
    let diameter = number(&nozzle);
    if diameter <= 0.0 {
        return Err(invalid(
            "The entered nozzle diameter is invalid, please re-enter:\n",
        ));
    }
    let printer_name = format!("{model_name} {nozzle} nozzle");
    if let Some((system, _, _)) =
        loaded
            .catalog
            .existing_preset(ProfileKind::Machine, &printer_name, None)
        && system
    {
        let mut diameters = String::new();
        for record in loaded
            .collection(ProfileKind::Machine)?
            .records
            .iter()
            .skip(1)
        {
            if raw_string(record.config.0.get("printer_model")) == model_name {
                diameters.push_str(&raw_string(record.config.0.get("printer_variant")));
                diameters.push_str("  ");
            }
        }
        return Ok(PrinterCreatePlan {
            model_name,
            nozzle,
            printer_name: printer_name.clone(),
            nozzle_diameter: diameter,
            source_printer: input.source_printer.clone(),
            printable_area,
            printable_height,
            system_preset: Some(SystemPresetRefusal {
                message: format!(
                    "The system preset does not allow creation.\nPlease re-enter the printer model or nozzle diameter.\n\nAvailable nozzle profiles for this printer:\n{diameters}\n\nChoose YES to switch existing preset:\n{printer_name}"
                ),
                preset: printer_name,
            }),
        });
    }
    Ok(PrinterCreatePlan {
        model_name,
        nozzle,
        printer_name,
        nozzle_diameter: diameter,
        source_printer: input.source_printer.clone(),
        printable_area,
        printable_height,
        system_preset: None,
    })
}

pub fn generate_process_presets_data(nozzle: f64) -> Vec<(&'static str, String)> {
    let diameter = f64::from(nozzle as f32);
    vec![
        ("layer_height", format_number(nozzle / 2.0)),
        ("initial_layer_print_height", format_number(nozzle / 2.0)),
        ("line_width", format_number(nozzle)),
        ("initial_layer_line_width", format_number(nozzle)),
        ("outer_wall_line_width", format_number(nozzle)),
        ("inner_wall_line_width", format_number(nozzle)),
        ("top_surface_line_width", format_number(nozzle)),
        ("sparse_infill_line_width", format_number(nozzle)),
        ("internal_solid_infill_line_width", format_number(nozzle)),
        ("support_line_width", format_number(nozzle)),
        (
            "wall_loops",
            format!("{}", std::cmp::max(2, (2.0 * 0.4 / diameter).ceil() as i64)),
        ),
        (
            "top_shell_layers",
            format!("{}", std::cmp::max(5, (5.0 * 0.4 / diameter).ceil() as i64)),
        ),
        (
            "bottom_shell_layers",
            format!("{}", std::cmp::max(3, (3.0 * 0.4 / diameter).ceil() as i64)),
        ),
    ]
}

#[derive(Clone, Debug, Deserialize)]
pub struct CreatePrinterPresetsRequest {
    pub input: PrinterCreateInput,
    #[serde(default)]
    pub base_printer: String,
    pub filament_sources: Vec<String>,
    pub process_sources: Vec<String>,
    pub process_template: bool,
    #[serde(default)]
    pub force_rewritten: bool,
    #[serde(default)]
    pub force_filament: bool,
    #[serde(default)]
    pub force_process: bool,
    pub timestamp: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CreatePrinterPresetsResult {
    pub presets: Vec<GeneratedPreset>,
    pub filament_failures: Vec<String>,
    pub process_failures: Vec<String>,
    pub printer_failures: Vec<String>,
}

fn template_prefix(name: &str) -> String {
    name.find(" @")
        .map_or(name, |index| &name[..index])
        .replace('/', "-")
}

fn save_clone(
    catalog_json: &str,
    kind: &str,
    source: &str,
    name: &str,
    options: (&BTreeMap<String, Value>, bool),
) -> Result<Value, SliceError> {
    let (overrides, force) = options;
    let parsed = ConfigOverrides::from_json(
        &serde_json::to_vec(overrides).map_err(|error| invalid(error.to_string()))?,
    )?;
    let bytes = preset_save_as_with_options(
        catalog_json,
        PresetRef { kind, name: source },
        name,
        &parsed,
        &PresetSaveOptions {
            overwrite: force,
            detach: true,
            ..PresetSaveOptions::default()
        },
    )?;
    serde_json::from_slice(&bytes)
        .map_err(|error| invalid(format!("generated {kind} preset is invalid JSON: {error}")))
}

pub fn create_printer_presets(
    catalog_json: &str,
    request: &CreatePrinterPresetsRequest,
) -> Result<CreatePrinterPresetsResult, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let plan = printer_create_plan(catalog_json, &request.input)?;
    let mut filament_failures = Vec::new();
    let mut process_failures = Vec::new();
    let mut printer_failures = Vec::new();
    let mut filament_targets = Vec::new();
    for source in &request.filament_sources {
        let prefix = template_prefix(source);
        let name = format!("{prefix} @{}", plan.printer_name);
        if loaded
            .collection(ProfileKind::Filament)?
            .find(&name)
            .is_some()
        {
            filament_failures.push(name.clone());
        }
        filament_targets.push((source.clone(), prefix, name));
    }
    let mut process_targets = Vec::new();
    for source in &request.process_sources {
        let prefix = template_prefix(source);
        let name = format!("{prefix} @{}", plan.printer_name);
        if loaded
            .collection(ProfileKind::Process)?
            .find(&name)
            .is_some()
        {
            process_failures.push(name.clone());
        }
        process_targets.push((source.clone(), prefix, name));
    }
    if loaded
        .collection(ProfileKind::Machine)?
        .find(&plan.printer_name)
        .is_some()
    {
        printer_failures.push(plan.printer_name.clone());
    }
    let force_filament = request.force_filament || request.force_rewritten;
    let force_process = request.force_process || request.force_rewritten;
    if (!filament_failures.is_empty() && !force_filament)
        || (!process_failures.is_empty() && !force_process)
        || (!printer_failures.is_empty() && !request.force_rewritten)
    {
        return Ok(CreatePrinterPresetsResult {
            presets: Vec::new(),
            filament_failures,
            process_failures,
            printer_failures,
        });
    }
    let mut presets = Vec::new();
    for (source, prefix, name) in filament_targets {
        let mut overrides = BTreeMap::new();
        overrides.insert("compatible_printers".to_owned(), json!([plan.printer_name]));
        let mut document = save_clone(
            catalog_json,
            "filament",
            &source,
            &name,
            (&overrides, force_filament),
        )?;
        let filament_id =
            filament_create_id(catalog_json, "", &prefix, || request.timestamp.clone())?;
        if let Value::Object(map) = &mut document {
            map.insert("filament_id".to_owned(), Value::String(filament_id));
        }
        presets.push(GeneratedPreset {
            kind: "filament",
            name,
            document,
        });
    }
    for (source, _prefix, name) in process_targets {
        let mut overrides = BTreeMap::new();
        overrides.insert("compatible_printers".to_owned(), json!([plan.printer_name]));
        if request.process_template {
            for (key, value) in generate_process_presets_data(plan.nozzle_diameter) {
                overrides.insert(key.to_owned(), Value::String(value));
            }
        }
        let document = save_clone(
            catalog_json,
            "process",
            &source,
            &name,
            (&overrides, force_process),
        )?;
        presets.push(GeneratedPreset {
            kind: "process",
            name,
            document,
        });
    }
    let source_config =
        super::super::preset_editor::preset_config(catalog_json, "machine", &plan.source_printer)?;
    let nozzle_count = match source_config.0.get("nozzle_diameter") {
        Some(RawConfigValue::List(values)) => values.len().max(1),
        _ => 1,
    };
    let mut overrides = BTreeMap::new();
    if request.input.create_nozzle {
        let nozzle_source = super::super::preset_editor::preset_config(
            catalog_json,
            "machine",
            &request.input.source_printer,
        )?;
        for key in [
            "printable_area",
            "printable_height",
            "bed_custom_model",
            "bed_custom_texture",
        ] {
            if let Some(value) = nozzle_source.0.get(key) {
                overrides.insert(key.to_owned(), config_value(value));
            }
        }
    }
    overrides.insert(
        "printer_model".to_owned(),
        Value::String(plan.model_name.clone()),
    );
    overrides.insert(
        "printer_variant".to_owned(),
        Value::String(plan.nozzle.clone()),
    );
    overrides.insert(
        "nozzle_diameter".to_owned(),
        Value::Array(vec![Value::String(plan.nozzle.clone()); nozzle_count]),
    );
    if let Some(area) = &plan.printable_area {
        overrides.insert("printable_area".to_owned(), json!(area));
        overrides.insert(
            "printable_height".to_owned(),
            Value::String(format_number(plan.printable_height.unwrap_or_default())),
        );
        overrides.insert(
            "bed_custom_model".to_owned(),
            Value::String(request.input.bed_custom_model.clone()),
        );
        overrides.insert(
            "bed_custom_texture".to_owned(),
            Value::String(request.input.bed_custom_texture.clone()),
        );
    }
    let document = save_clone(
        catalog_json,
        "machine",
        if request.base_printer.is_empty() {
            &plan.source_printer
        } else {
            &request.base_printer
        },
        &plan.printer_name,
        (&overrides, request.force_rewritten),
    )?;
    presets.push(GeneratedPreset {
        kind: "machine",
        name: plan.printer_name.clone(),
        document,
    });
    Ok(CreatePrinterPresetsResult {
        presets,
        filament_failures: Vec::new(),
        process_failures: Vec::new(),
        printer_failures: Vec::new(),
    })
}
