use super::super::collection::PresetRecord;
use super::super::loaded::{LoadedCatalog, loaded_catalog};
use super::options::{filament_blocked_keys, filament_vendors_sorted};
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
fn raw_string(v: Option<&RawConfigValue>) -> String {
    match v {
        Some(RawConfigValue::Text(t)) => t.clone(),
        Some(RawConfigValue::List(a)) => a
            .first()
            .and_then(|x| {
                if let RawConfigValue::Text(t) = x {
                    Some(t.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default(),
        _ => String::new(),
    }
}
fn raw_strings(v: Option<&RawConfigValue>) -> Vec<String> {
    match v {
        Some(RawConfigValue::List(a)) => a
            .iter()
            .filter_map(|x| {
                if let RawConfigValue::Text(t) = x {
                    Some(t.clone())
                } else {
                    None
                }
            })
            .collect(),
        Some(RawConfigValue::Text(t)) if !t.is_empty() => vec![t.clone()],
        _ => Vec::new(),
    }
}
fn installed(loaded: &LoadedCatalog, r: &PresetRecord, names: &[String]) -> bool {
    if !r.system {
        return true;
    }
    if names.iter().any(|n| n == &r.name) {
        return true;
    }
    loaded
        .catalog
        .selectable_position(ProfileKind::Filament, &r.name)
        .map(|p| loaded.catalog.document(p))
        .and_then(|d| d.fields.get("renamed_from"))
        .and_then(|v| {
            if let RawConfigValue::Text(t) = v {
                Some(t.clone())
            } else {
                None
            }
        })
        .is_some_and(|s| s.split(';').any(|n| names.iter().any(|i| i == n)))
}
fn nozzle_map(printer: &str) -> f64 {
    let lower = printer.to_ascii_lowercase();
    let value = if let Some(i) = lower.find(" nozzle)") {
        let b = &lower[..i];
        b.rfind('(').map_or(b, |o| &b[o + 1..])
    } else if let Some(i) = lower.find(" nozzle") {
        let b = &lower[..i];
        b.rfind(' ').map_or(b, |s| &b[s + 1..])
    } else {
        lower.as_str()
    };
    match value {
        "0.15" => 0.15,
        "0.2" => 0.2,
        "0.25" => 0.25,
        "0.3" => 0.3,
        "0.35" => 0.35,
        "0.4" => 0.4,
        "0.5" => 0.5,
        "0.6" => 0.6,
        "0.75" => 0.75,
        "0.8" => 0.8,
        "1.0" => 1.0,
        "1.2" => 1.2,
        "1.75" => 1.75,
        _ => 0.0,
    }
}
fn before_space(t: &str) -> &str {
    t.rfind(' ').map_or(t, |s| &t[s + 1..])
}
fn filter_nozzle(p: &str) -> Option<f64> {
    let l = p.to_ascii_lowercase();
    let t = if let Some(i) = l.find(" nozzle)") {
        let b = &l[..i];
        b.rfind('(').map_or(b, |o| &b[o + 1..])
    } else if let Some(i) = l.find(" nozzle") {
        before_space(&l[..i])
    } else {
        return None;
    };
    match nozzle_map(t) {
        v if v > 0.0 => Some(v),
        _ => None,
    }
}
fn sort_nozzle(p: &str) -> Option<f64> {
    let i = p.find(" nozzle")?;
    Some(nozzle_map(before_space(&p[..i])))
}
fn sort_printers(v: &mut [String]) {
    v.sort_by(|a, b| {
        let (Some(x), Some(y)) = (sort_nozzle(a), sort_nozzle(b)) else {
            return a.cmp(b);
        };
        if x == y {
            return a.cmp(b);
        }
        let (dx, dy) = ((x - 0.4).abs(), (y - 0.4).abs());
        if dx == dy {
            x.partial_cmp(&y).unwrap()
        } else {
            dx.partial_cmp(&dy).unwrap()
        }
    });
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
    pub vendors: Vec<String>,
    pub blocked_keys: Vec<u32>,
    pub types: Vec<String>,
    pub base: Vec<FilamentBaseChoice>,
    pub by_printer: Vec<PrinterFilamentChoice>,
}
pub fn filament_create_choices(
    catalog_json: &str,
    filament_type: &str,
    installed_names: &[String],
) -> Result<FilamentCreateChoices, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let filaments = loaded.collection(ProfileKind::Filament)?;
    let mut types = BTreeSet::new();
    for r in filaments
        .records
        .iter()
        .filter(|r| !r.default && !r.filament_id.is_empty() && r.filament_id != "null")
    {
        let t = raw_string(r.config.0.get("filament_type"));
        if !t.is_empty() {
            types.insert(t);
        }
    }
    let mut visible = Vec::new();
    for (p, m, v) in loaded.catalog.printer_identities() {
        if loaded.catalog.is_visible_printer(p, (&m, &v)) {
            visible.push(loaded.catalog.document(p).name.clone());
        }
    }
    let visible_set: BTreeSet<&str> = visible.iter().map(String::as_str).collect();
    let valid: Vec<String> = visible
        .iter()
        .filter(|p| filter_nozzle(p).is_some())
        .cloned()
        .collect();
    let mut groups: BTreeMap<String, Vec<&PresetRecord>> = BTreeMap::new();
    for r in filaments.records.iter().filter(|r| {
        !r.default
            && !r.filament_id.is_empty()
            && r.filament_id != "null"
            && installed(&loaded, r, installed_names)
    }) {
        if !raw_string(r.config.0.get("inherits")).is_empty()
            || raw_string(r.config.0.get("filament_type")) != filament_type
        {
            continue;
        }
        groups.entry(r.filament_id.clone()).or_default().push(r);
    }
    let mut base = Vec::new();
    let mut suffix = 0usize;
    let mut labels = BTreeSet::new();
    for (id, records) in groups {
        let names: BTreeSet<String> = records
            .iter()
            .map(|r| {
                r.name
                    .find(" @")
                    .map_or(r.name.clone(), |i| r.name[..i].to_owned())
            })
            .collect();
        let mut rows = Vec::new();
        for r in &records {
            let cp = raw_strings(r.config.0.get("compatible_printers"));
            let ps: Vec<String> = if cp.is_empty() {
                valid.clone()
            } else {
                cp.into_iter()
                    .filter(|p| visible_set.contains(p.as_str()) && filter_nozzle(p).is_some())
                    .collect()
            };
            for p in ps {
                rows.push(PrinterPresetRow {
                    printer: p,
                    preset: r.name.clone(),
                });
            }
        }
        let mut order: Vec<String> = rows.iter().map(|r| r.printer.clone()).collect();
        sort_printers(&mut order);
        rows.sort_by_key(|r| {
            order
                .iter()
                .position(|p| p == &r.printer)
                .unwrap_or(usize::MAX)
        });
        for mut label in names {
            if !labels.insert(label.clone()) {
                suffix += 1;
                label = format!("{label}_{suffix}");
                labels.insert(label.clone());
            }
            base.push(FilamentBaseChoice {
                label,
                filament_id: id.clone(),
                printers: rows.clone(),
            });
        }
    }
    base.sort_by(|a, b| {
        a.label
            .to_lowercase()
            .cmp(&b.label.to_lowercase())
            .then_with(|| a.label.cmp(&b.label))
    });
    let mut by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in filaments.records.iter().filter(|r| {
        !r.default
            && !r.filament_id.is_empty()
            && r.filament_id != "null"
            && installed(&loaded, r, installed_names)
    }) {
        let inh = raw_string(r.config.0.get("inherits"));
        let inherited = if inh.is_empty() {
            None
        } else {
            filaments
                .find(&inh)
                .map(|i| raw_string(filaments.records[i].config.0.get("filament_type")))
                .filter(|t| !t.is_empty())
        };
        let t = inherited.unwrap_or_else(|| raw_string(r.config.0.get("filament_type")));
        if t != filament_type {
            continue;
        }
        let cp = raw_strings(r.config.0.get("compatible_printers"));
        let ps: Vec<String> = if cp.is_empty() {
            valid.clone()
        } else {
            cp.into_iter()
                .filter(|p| visible_set.contains(p.as_str()) && filter_nozzle(p).is_some())
                .collect()
        };
        for p in ps {
            by.entry(p).or_default().insert(r.name.clone());
        }
    }
    let mut pr: Vec<String> = by.keys().cloned().collect();
    sort_printers(&mut pr);
    Ok(FilamentCreateChoices {
        vendors: filament_vendors_sorted(),
        blocked_keys: filament_blocked_keys(),
        types: types.into_iter().collect(),
        base,
        by_printer: pr
            .into_iter()
            .map(|p| PrinterFilamentChoice {
                printer: p.clone(),
                presets: by.remove(&p).unwrap_or_default().into_iter().collect(),
            })
            .collect(),
    })
}
