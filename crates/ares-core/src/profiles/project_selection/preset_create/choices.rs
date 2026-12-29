use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::super::collection::PresetRecord;
use super::super::loaded::loaded_catalog;
use super::{NOZZLES, raw_string};
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};

pub(super) fn raw_strings(value: Option<&RawConfigValue>) -> Vec<String> {
    match value {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .filter_map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        Some(RawConfigValue::Text(text)) if !text.is_empty() => vec![text.clone()],
        _ => Vec::new(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterPresetRow {
    pub printer: String,
    pub preset: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FilamentBaseChoice {
    pub label: String,
    pub filament_id: String,
    pub printers: Vec<PrinterPresetRow>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterFilamentChoice {
    pub printer: String,
    pub presets: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FilamentCreateChoices {
    pub types: Vec<String>,
    pub base: Vec<FilamentBaseChoice>,
    pub by_printer: Vec<PrinterFilamentChoice>,
}

fn nozzle_diameter(printer: &str) -> Option<f32> {
    let lower = printer.to_ascii_lowercase();
    let value = if let Some(index) = lower.find(" nozzle)") {
        let before = &lower[..index];
        let open = before.rfind('(')?;
        &before[open + 1..]
    } else {
        let index = lower.find(" nozzle")?;
        let before = &lower[..index];
        let space = before.rfind(' ')?;
        &before[space + 1..]
    };
    NOZZLES
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, value)| *value)
}

fn visible_printer(printer: &str, visible: &BTreeSet<&str>) -> bool {
    visible.contains(printer) && nozzle_diameter(printer).is_some()
}

fn sort_printers(printers: &mut [String]) {
    printers.sort_by(|left, right| {
        let (Some(a), Some(b)) = (nozzle_diameter(left), nozzle_diameter(right)) else {
            return left.cmp(right);
        };
        if a == b {
            return left.cmp(right);
        }
        let (da, db) = ((a - 0.4).abs(), (b - 0.4).abs());
        if da == db {
            a.partial_cmp(&b).unwrap()
        } else {
            da.partial_cmp(&db).unwrap()
        }
    });
}

pub fn filament_create_choices(
    catalog_json: &str,
    filament_type: &str,
) -> Result<FilamentCreateChoices, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let filaments = loaded.collection(ProfileKind::Filament)?;
    let mut types = BTreeSet::new();
    for record in filaments.records.iter().filter(|record| !record.default) {
        let kind = raw_string(record.config.0.get("filament_type"));
        if !kind.is_empty() {
            types.insert(kind);
        }
    }
    let mut visible = Vec::new();
    for (position, model, variant) in loaded.catalog.printer_identities() {
        if loaded
            .catalog
            .is_visible_printer(position, (&model, &variant))
        {
            visible.push(loaded.catalog.document(position).name.clone());
        }
    }
    let visible_set: BTreeSet<&str> = visible.iter().map(String::as_str).collect();
    let valid_printers: Vec<String> = visible
        .iter()
        .filter(|printer| nozzle_diameter(printer).is_some())
        .cloned()
        .collect();
    let mut groups: BTreeMap<String, Vec<&PresetRecord>> = BTreeMap::new();
    for record in filaments
        .records
        .iter()
        .filter(|record| !record.default && !record.filament_id.is_empty())
    {
        if !raw_string(record.config.0.get("inherits")).is_empty() {
            continue;
        }
        if raw_string(record.config.0.get("filament_type")) != filament_type {
            continue;
        }
        groups
            .entry(record.filament_id.clone())
            .or_default()
            .push(record);
    }
    let mut base = Vec::new();
    let mut suffix = 0usize;
    let mut labels: BTreeSet<String> = BTreeSet::new();
    for (filament_id, records) in groups {
        let names: BTreeSet<String> = records
            .iter()
            .map(|record| {
                record
                    .name
                    .find(" @")
                    .map_or(record.name.clone(), |index| record.name[..index].to_owned())
            })
            .collect();
        let mut label = names.iter().next().cloned().unwrap_or_default();
        if !labels.insert(label.clone()) {
            suffix += 1;
            label = format!("{label}_{suffix}");
            labels.insert(label.clone());
        }
        let mut rows = Vec::new();
        for record in records {
            let compatible = raw_strings(record.config.0.get("compatible_printers"));
            let printers: Vec<String> = if compatible.is_empty() {
                valid_printers.clone()
            } else {
                compatible
                    .into_iter()
                    .filter(|printer| visible_printer(printer, &visible_set))
                    .collect()
            };
            for printer in printers {
                rows.push(PrinterPresetRow {
                    printer,
                    preset: record.name.clone(),
                });
            }
        }
        let mut printer_order: Vec<String> = rows.iter().map(|row| row.printer.clone()).collect();
        sort_printers(&mut printer_order);
        rows.sort_by_key(|row| {
            printer_order
                .iter()
                .position(|printer| printer == &row.printer)
                .unwrap_or(usize::MAX)
        });
        base.push(FilamentBaseChoice {
            label,
            filament_id,
            printers: rows,
        });
    }
    let mut by_printer: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for record in filaments.records.iter().filter(|record| {
        !record.default && !record.filament_id.is_empty() && record.filament_id != "null"
    }) {
        let inherit = raw_string(record.config.0.get("inherits"));
        let type_value = if inherit.is_empty() {
            raw_string(record.config.0.get("filament_type"))
        } else {
            filaments
                .find(&inherit)
                .map(|index| raw_string(filaments.records[index].config.0.get("filament_type")))
                .unwrap_or_default()
        };
        if type_value != filament_type {
            continue;
        }
        let compatible = raw_strings(record.config.0.get("compatible_printers"));
        let printers: Vec<String> = if compatible.is_empty() {
            valid_printers.clone()
        } else {
            compatible
                .into_iter()
                .filter(|printer| visible_printer(printer, &visible_set))
                .collect()
        };
        for printer in printers {
            by_printer
                .entry(printer)
                .or_default()
                .insert(record.name.clone());
        }
    }
    let mut printer_names: Vec<String> = by_printer.keys().cloned().collect();
    sort_printers(&mut printer_names);
    let by_printer = printer_names
        .into_iter()
        .map(|printer| PrinterFilamentChoice {
            presets: by_printer
                .remove(&printer)
                .unwrap_or_default()
                .into_iter()
                .collect(),
            printer,
        })
        .collect();
    Ok(FilamentCreateChoices {
        types: types.into_iter().collect(),
        base,
        by_printer,
    })
}
