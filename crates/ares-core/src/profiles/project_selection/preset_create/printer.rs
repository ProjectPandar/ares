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

mod create;
pub use create::create_printer_presets;
