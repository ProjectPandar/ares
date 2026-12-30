//! Printer create page choices and core rules from
//! `CreatePresetsDialog.cpp:131-224, 3053-3240`; tables live in `printer_tables.rs`.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::Serialize;

use super::super::loaded::loaded_catalog;
use super::super::preset_editor::invalid;
use super::printer_tables::{PRINTER_MODELS, PRINTER_NOZZLES};
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};

static VENDORS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| PRINTER_MODELS.iter().map(|(vendor, _)| *vendor).collect());

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateOptions {
    pub vendors: &'static [&'static str],
    pub models: &'static [(&'static str, &'static [&'static str])],
    pub nozzles: &'static [&'static str],
    pub bed_x: &'static str,
    pub bed_y: &'static str,
    pub origin_x: &'static str,
    pub origin_y: &'static str,
    pub max_height: &'static str,
}

pub fn printer_create_options() -> PrinterCreateOptions {
    PrinterCreateOptions {
        vendors: VENDORS.as_slice(),
        models: PRINTER_MODELS,
        nozzles: PRINTER_NOZZLES,
        bed_x: "200",
        bed_y: "200",
        origin_x: "0",
        origin_y: "0",
        max_height: "200",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateChoice {
    pub name: String,
    pub vendor: String,
    pub model: String,
    pub variant: String,
    pub nozzles: Vec<String>,
    pub root: bool,
    pub template_allowed: bool,
    pub default_template: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateChoices {
    pub printers: Vec<PrinterCreateChoice>,
    /// "Create Nozzle for Existing Printer" page 1 choices: model names, one per model.
    pub nozzle_models: Vec<String>,
    pub template_filaments: Vec<String>,
    pub template_processes: Vec<String>,
}

fn values(value: Option<&RawConfigValue>) -> Vec<String> {
    match value {
        Some(RawConfigValue::List(list)) => list
            .iter()
            .filter_map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        Some(RawConfigValue::Text(text)) => vec![text.clone()],
        _ => Vec::new(),
    }
}

pub fn printer_create_choices(catalog_json: &str) -> Result<PrinterCreateChoices, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Machine)?;
    let mut printers = Vec::new();
    let mut nozzle_models = BTreeSet::new();
    for (position, model, variant) in loaded.catalog.printer_identities() {
        if !loaded
            .catalog
            .is_visible_printer(position, (&model, &variant))
        {
            continue;
        }
        let document = loaded.catalog.document(position);
        if document.instantiation.as_deref() == Some("false") {
            continue;
        }
        let Some(record) = collection
            .records
            .iter()
            .find(|record| record.name == document.name)
        else {
            continue;
        };
        if record.default {
            continue;
        }
        let vendor = loaded.catalog.vendor_name(position).to_owned();
        let nozzles = values(record.config.0.get("nozzle_diameter"));
        let root = record.config.string("inherits").is_empty();
        let template_allowed = nozzles.len() <= 1;
        let model = if model.is_empty() {
            record.name.clone()
        } else {
            model
        };
        if root && !model.is_empty() {
            nozzle_models.insert(model.clone());
        }
        printers.push(PrinterCreateChoice {
            name: record.name.clone(),
            vendor,
            model,
            variant,
            nozzles,
            root,
            template_allowed,
            default_template: template_allowed,
        });
    }
    let template_names = |kind: ProfileKind| -> Vec<String> {
        loaded
            .catalog
            .all_positions(kind)
            .into_iter()
            .filter(|&position| loaded.catalog.vendor_id(position) == Some("Template"))
            .filter_map(|position| {
                let document = loaded.catalog.document(position);
                (document.instantiation.as_deref() == Some("false")).then(|| document.name.clone())
            })
            .collect()
    };
    Ok(PrinterCreateChoices {
        printers,
        nozzle_models: nozzle_models.into_iter().collect(),
        template_filaments: template_names(ProfileKind::Filament),
        template_processes: template_names(ProfileKind::Process),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterPage2Model {
    pub label: String,
    pub preset: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterPage2Choices {
    pub vendors: Vec<String>,
    pub models: Vec<PrinterPage2Model>,
}

fn my_stof(text: &str) -> f64 {
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse().unwrap_or(0.0)
}

/// `printer_preset_sort_with_nozzle_diameter` (`CreatePresetsDialog.cpp:3168-3240`):
/// labels are `model @ variant nozzle`; models with another nozzle count are omitted;
/// variants are ordered around the chosen nozzle (chosen nozzle first).
pub fn printer_page2_choices(
    catalog_json: &str,
    vendor: Option<&str>,
    selected_printer: Option<&str>,
    nozzle: f64,
) -> Result<PrinterPage2Choices, SliceError> {
    let choices = printer_create_choices(catalog_json)?;
    let mut vendors = BTreeSet::new();
    for printer in &choices.printers {
        vendors.insert(printer.vendor.clone());
    }
    let selected = selected_printer
        .and_then(|name| choices.printers.iter().find(|printer| printer.name == name));
    let nozzle_size = selected.map_or(1, |printer| printer.nozzles.len().max(1));
    let mut pairs: Vec<(f64, String, String)> = Vec::new();
    if let Some(vendor) = vendor {
        for printer in choices.printers.iter().filter(|printer| {
            printer.vendor == vendor && printer.nozzles.len().max(1) == nozzle_size
        }) {
            let variant = printer.variant.clone();
            let label = format!("{} @ {} nozzle", printer.model, variant);
            pairs.push((my_stof(&variant), label, printer.name.clone()));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut nearest = None;
    let mut best = f64::MAX;
    for (index, (diameter, _, _)) in pairs.iter().enumerate() {
        let diff = (nozzle - diameter).abs();
        if diff < best {
            best = diff;
            nearest = Some(index);
            if diff == 0.0 {
                break;
            }
        }
    }
    let mut models = Vec::new();
    if let Some(index) = nearest {
        let mut left = Some(index);
        let mut right = index + 1;
        while left.is_some() || right < pairs.len() {
            let pick = match (left, right < pairs.len()) {
                (Some(l), true) => {
                    let ld = (nozzle - pairs[l].0).abs();
                    let rd = (nozzle - pairs[right].0).abs();
                    if ld < rd {
                        left = l.checked_sub(1);
                        l
                    } else {
                        let r = right;
                        right += 1;
                        r
                    }
                }
                (Some(l), false) => {
                    left = l.checked_sub(1);
                    l
                }
                (None, true) => {
                    let r = right;
                    right += 1;
                    r
                }
                _ => break,
            };
            let (_, label, preset) = &pairs[pick];
            models.push(PrinterPage2Model {
                label: label.clone(),
                preset: preset.clone(),
            });
        }
    }
    Ok(PrinterPage2Choices {
        vendors: vendors.into_iter().collect(),
        models,
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterPage2Presets {
    pub filaments: Vec<String>,
    pub processes: Vec<String>,
}

/// Page 2 lists (`CreatePresetsDialog.cpp:2580-2600, 2656-2806`): empty until a
/// printer model is chosen; template mode lists Template presets with
/// `instantiation: false`, current mode lists the base printer's compatible presets.
pub fn printer_page2_presets(
    catalog_json: &str,
    base_printer: Option<&str>,
    template: bool,
) -> Result<PrinterPage2Presets, SliceError> {
    let Some(base_printer) = base_printer.filter(|name| !name.is_empty()) else {
        return Ok(PrinterPage2Presets {
            filaments: Vec::new(),
            processes: Vec::new(),
        });
    };
    if template {
        let choices = printer_create_choices(catalog_json)?;
        return Ok(PrinterPage2Presets {
            filaments: choices.template_filaments,
            processes: choices.template_processes,
        });
    }
    let filtered =
        crate::profiles::compatible::filter_compatible_presets(catalog_json, base_printer, None)?;
    let value = serde_json::to_value(filtered).map_err(|error| invalid(error.to_string()))?;
    let names = |key: &str| -> Vec<String> {
        value[key]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(PrinterPage2Presets {
        filaments: names("filaments"),
        processes: names("processes"),
    })
}

pub const PRINTER_NAME_EXISTS_MESSAGE: &str = "The printer preset you created already has a preset with the same name. Do you want to overwrite it?\n\tYes: Overwrite the printer preset with the same name, and filament and process presets with the same preset name will be recreated and filament and process presets without the same preset name will be reserved.\n\tCancel: Do not create a preset; return to the creation interface.";

pub fn printer_create_missing_filament_message() -> &'static str {
    "You need to select at least one filament preset."
}

pub fn printer_create_missing_process_message() -> &'static str {
    "You need to select at least one process preset."
}

fn failed_message(prefix: &str, failures: &[String]) -> String {
    let mut message = format!("{prefix} failed. As follows:\n");
    for failure in failures {
        message.push('\t');
        message.push_str(failure);
        message.push('\n');
    }
    message.push_str("\nDo you want to rewrite it?");
    message
}

pub fn printer_create_filament_failed_message(failures: &[String]) -> String {
    failed_message("Create filament presets", failures)
}

pub fn printer_create_process_failed_message(failures: &[String]) -> String {
    failed_message("Create process presets", failures)
}

pub fn printer_create_name_exists(
    catalog_json: &str,
    printer_name: &str,
) -> Result<bool, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    Ok(loaded
        .collection(ProfileKind::Machine)?
        .find(printer_name)
        .is_some())
}
