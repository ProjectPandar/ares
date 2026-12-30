//! Printer create page choices and core rules from
//! `CreatePresetsDialog.cpp:131-224, 3053-3240`; tables live in `printer_tables.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use serde::Serialize;

use super::super::loaded::loaded_catalog;
use super::printer_tables::{PRINTER_MODELS, PRINTER_NOZZLES};
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};

static VENDORS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| PRINTER_MODELS.iter().map(|(vendor, _)| *vendor).collect());
static MODELS: LazyLock<BTreeMap<&'static str, &'static [&'static str]>> = LazyLock::new(|| {
    PRINTER_MODELS
        .iter()
        .map(|(vendor, models)| (*vendor, *models))
        .collect()
});

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateOptions {
    pub vendors: &'static [&'static str],
    pub models: &'static BTreeMap<&'static str, &'static [&'static str]>,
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
        models: &MODELS,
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
