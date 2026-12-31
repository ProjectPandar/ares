//! Printer create page choices and core rules from
//! `CreatePresetsDialog.cpp:131-224, 2580-3240`; tables live in `printer_tables.rs`.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::Serialize;

use super::super::collection::Collection;
use super::super::loaded::loaded_catalog;
use super::printer_tables::{PRINTER_MODELS, PRINTER_NOZZLES};
use crate::profiles::catalog::Catalog;
use crate::profiles::compatible::filter_compatible_presets;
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
    pub visible: bool,
    pub template_allowed: bool,
    pub default_template: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateChoices {
    pub printers: Vec<PrinterCreateChoice>,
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

fn create_choices_from(catalog: &Catalog) -> Result<PrinterCreateChoices, SliceError> {
    let collection = Collection::load(catalog, ProfileKind::Machine)?;
    let mut printers = Vec::new();
    let mut nozzle_models = BTreeSet::new();
    for (position, model, variant) in catalog.printer_identities() {
        let document = catalog.document(position);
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
        let vendor = catalog.vendor_id(position).unwrap_or("").to_owned();
        let visible = catalog.is_visible_printer(position, (&model, &variant));
        let nozzles = values(record.config.0.get("nozzle_diameter"));
        let root = record.config.string("inherits").is_empty();
        let template_allowed = nozzles.len() <= 1;
        let model = if model.is_empty() {
            record.name.clone()
        } else {
            model
        };
        if root && visible && !model.is_empty() {
            nozzle_models.insert(model.clone());
        }
        printers.push(PrinterCreateChoice {
            name: record.name.clone(),
            vendor,
            model,
            variant,
            nozzles,
            root,
            visible,
            template_allowed,
            default_template: template_allowed,
        });
    }
    let template_names = |kind: ProfileKind| -> Vec<String> {
        catalog
            .all_positions(kind)
            .into_iter()
            .filter(|&position| catalog.vendor_id(position) == Some("Template"))
            .filter_map(|position| {
                let document = catalog.document(position);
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

pub fn printer_create_choices(catalog_json: &str) -> Result<PrinterCreateChoices, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    create_choices_from(&loaded.catalog)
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

fn my_stof(text: &str) -> f32 {
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse().unwrap_or(0.0)
}

fn ordered_page2_models(
    pairs: &[(f32, String, String)],
    nozzle: f32,
    nearest: Option<usize>,
) -> Vec<PrinterPage2Model> {
    let mut models = Vec::new();
    let Some(index) = nearest else {
        for (_, label, preset) in pairs {
            models.push(PrinterPage2Model {
                label: label.clone(),
                preset: preset.clone(),
            });
        }
        return models;
    };
    let mut left = Some(index);
    let mut right = index + 1;
    while left.is_some() || right < pairs.len() {
        let pick = match (left, right < pairs.len()) {
            (Some(l), true) if (nozzle - pairs[l].0).abs() < (nozzle - pairs[right].0).abs() => {
                left = l.checked_sub(1);
                l
            }
            (_, true) => {
                right += 1;
                right - 1
            }
            (Some(l), false) => {
                left = l.checked_sub(1);
                l
            }
            (None, false) => break,
        };
        let (_, label, preset) = &pairs[pick];
        models.push(PrinterPage2Model {
            label: label.clone(),
            preset: preset.clone(),
        });
    }
    models
}

fn page2_choices_from(
    catalog: &Catalog,
    vendor: Option<&str>,
    selected_printer: Option<&str>,
    nozzle: f32,
    installed_models: &BTreeSet<String>,
) -> Result<PrinterPage2Choices, SliceError> {
    let choices = create_choices_from(catalog)?;
    let vendors = catalog.vendor_model_ids();
    let mut installed_nozzles = std::collections::BTreeMap::new();
    for printer in &choices.printers {
        if printer.root && printer.visible && installed_models.contains(&printer.model) {
            installed_nozzles
                .entry(printer.model.clone())
                .or_insert(printer.nozzles.len().max(1));
        }
    }
    let selected = selected_printer
        .and_then(|name| choices.printers.iter().find(|printer| printer.name == name));
    let selected_model = selected.map(|printer| printer.model.as_str()).unwrap_or("");
    let nozzle_size = installed_nozzles.get(selected_model).copied().unwrap_or(1);
    let mut pairs: Vec<(f32, String, String)> = Vec::new();
    if let Some(vendor) = vendor
        && let Some(models) = catalog.vendor_models_for_id(vendor)
    {
        for model in models {
            let count = installed_nozzles.get(&model.name).copied().unwrap_or(1);
            if count != nozzle_size {
                continue;
            }
            for variant in &model.variants {
                let label = format!("{} @ {} nozzle", model.name, variant);
                let preset = choices
                    .printers
                    .iter()
                    .find(|printer| printer.model == model.name && printer.variant == *variant)
                    .map(|printer| printer.name.clone())
                    .unwrap_or_default();
                pairs.push((my_stof(variant), label, preset));
            }
        }
    }
    crate::geometry::fixed_gcc_sort_by(&mut pairs, |a, b| a.0 < b.0);
    let mut nearest = None;
    let mut best = 1.0_f32;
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
    Ok(PrinterPage2Choices {
        vendors,
        models: ordered_page2_models(&pairs, nozzle, nearest),
    })
}

/// `printer_preset_sort_with_nozzle_diameter` (`CreatePresetsDialog.cpp:3168-3240`).
pub fn printer_page2_choices(
    catalog_json: &str,
    vendor: Option<&str>,
    selected_printer: Option<&str>,
    nozzle: f32,
) -> Result<PrinterPage2Choices, SliceError> {
    let handle = crate::profiles::catalog::PresetCatalogHandle::from_json(catalog_json)?;
    handle.printer_page2_choices(vendor, selected_printer, nozzle)
}

impl crate::profiles::catalog::PresetCatalogHandle {
    pub fn printer_page2_choices(
        &self,
        vendor: Option<&str>,
        selected_printer: Option<&str>,
        nozzle: f32,
    ) -> Result<PrinterPage2Choices, SliceError> {
        let catalog = self.catalog();
        let choices = create_choices_from(catalog)?;
        let installed: BTreeSet<String> = choices.nozzle_models.iter().cloned().collect();
        page2_choices_from(catalog, vendor, selected_printer, nozzle, &installed)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterPage2Presets {
    pub filaments: Vec<String>,
    pub processes: Vec<String>,
}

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
    let filtered = filter_compatible_presets(catalog_json, base_printer, None)?;
    Ok(PrinterPage2Presets {
        filaments: filtered.filaments,
        processes: filtered.processes,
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
