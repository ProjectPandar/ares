//! Printer bed model and texture selection (`Bed3D::detect_type`
//! `slic3r/GUI/3DBed.cpp:458-487`, `Plater::set_bed_shape`
//! `slic3r/GUI/Plater.cpp:21862-21886`, `Preset.cpp:5276-5298`,
//! `PresetBundle.cpp:1538-1591`). No filesystem check: the page owns files.

use serde::Serialize;

use super::bed_parts::{BedPart, bed_parts};
use super::catalog::Catalog;
use super::preset_config;
use super::project_selection::loaded_catalog;
use super::project_selection::preset_editor::{draft, spec};
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, ProfileKind, SliceError};

/// A bed file selected from a vendor model or a custom preset value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BedFile {
    Vendor { vendor: String, file: String },
    Custom { value: String },
}

/// Selected printer's bed inputs (`Tab.cpp:2847-2858`, `3DBed.cpp:270-305`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BedAssets {
    pub model: Option<BedFile>,
    pub texture: Option<BedFile>,
    pub bed_type_logo: bool,
    pub cali_lines: bool,
    pub parts: Vec<BedPart>,
}

pub(super) fn raw_text(value: Option<&RawConfigValue>) -> String {
    match value {
        Some(RawConfigValue::Text(text)) => text.clone(),
        Some(value) => value.token().unwrap_or_default(),
        None => String::new(),
    }
}

pub(super) fn point_list(value: Option<&RawConfigValue>) -> Vec<[f64; 2]> {
    let Some(value) = value else {
        return Vec::new();
    };
    let serialized = match value {
        RawConfigValue::Text(text) => text.clone(),
        RawConfigValue::Number(number) => number.to_string(),
        RawConfigValue::List(values) => values
            .iter()
            .filter_map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                RawConfigValue::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => return Vec::new(),
    };
    let Ok(decoded) = crate::decode_config_value_by_key("printable_area", &serialized) else {
        return Vec::new();
    };
    serde_json::from_str(&decoded).unwrap_or_default()
}

/// `make_counter_clockwise` (`ClipperUtils.cpp:1568-1576`): `Polygon::new_scale`
/// treats area >= 0 as counter-clockwise and reverses a clockwise list.
pub(super) fn counter_clockwise(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut area = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        area += current[0] * next[1] - current[1] * next[0];
    }
    if area < 0.0 {
        points.reverse();
    }
    points
}

fn has_suffix(value: &str, suffixes: &[&str]) -> bool {
    let lower = value.to_ascii_lowercase();
    suffixes.iter().any(|suffix| lower.ends_with(suffix))
}

fn vendor_file(vendor: &str, file: &str) -> Option<BedFile> {
    (!file.is_empty()).then(|| BedFile::Vendor {
        vendor: vendor.to_owned(),
        file: file.to_owned(),
    })
}

/// The selected printer's model, texture and BBL flags with `overrides`
/// applied to the selected preset (parents stay as loaded).
pub fn bed_assets(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
    bed_type: &str,
) -> Result<BedAssets, SliceError> {
    let spec = spec("machine")?;
    let original = preset_config(catalog_json, "machine", name)?;
    let (edited, _) = draft(&spec, &original, overrides, None)?;
    let loaded = loaded_catalog(catalog_json)?;
    let catalog = &loaded.catalog;
    let position = catalog
        .selectable_position(ProfileKind::Machine, name)
        .filter(|&position| catalog.missing_parent(position).is_none())
        .ok_or_else(|| {
            SliceError::InvalidInput(format!("Printer preset {name:?} is not available"))
        })?;

    let shape = counter_clockwise(point_list(edited.0.get("printable_area")));
    let custom_model = raw_text(edited.0.get("bed_custom_model"));
    let custom_texture = raw_text(edited.0.get("bed_custom_texture"));

    let model = if !custom_model.is_empty() {
        has_suffix(&custom_model, &[".stl"]).then_some(BedFile::Custom {
            value: custom_model,
        })
    } else {
        selected_model(catalog, position, &original, &shape)?
    };

    let texture = if !custom_texture.is_empty() {
        has_suffix(&custom_texture, &[".png", ".svg"]).then_some(BedFile::Custom {
            value: custom_texture,
        })
    } else {
        selected_texture(catalog, position, &original)
    };

    let printer_model = raw_text(edited.0.get("printer_model"));
    let first = catalog.vendor_model_by_name_first(&printer_model);
    let bed_type_logo = first.is_some_and(|(vendor, _)| vendor == "BBL");
    let cali_lines = bed_type_logo
        && first.is_some_and(|(_, model)| {
            matches!(model.model_id.as_str(), "BL-P001" | "BL-P002" | "C13")
        });
    let parts = if bed_type_logo {
        bed_parts(catalog, position, &original, &edited, bed_type)?
    } else {
        Vec::new()
    };

    Ok(BedAssets {
        model,
        texture,
        bed_type_logo,
        cali_lines,
        parts,
    })
}

fn selected_model(
    catalog: &Catalog,
    position: usize,
    stored: &super::project_selection::PresetConfig,
    shape: &[[f64; 2]],
) -> Result<Option<BedFile>, SliceError> {
    let chain = catalog.chain_positions(position)?;
    for current in chain.into_iter().rev() {
        let (area, printer_model) = if current == position {
            (
                point_list(stored.0.get("printable_area")),
                raw_text(stored.0.get("printer_model")),
            )
        } else {
            let values = catalog.resolved_values(current, &["printable_area", "printer_model"])?;
            (
                point_list(values.get("printable_area")),
                raw_text(values.get("printer_model")),
            )
        };
        if counter_clockwise(area) != shape {
            continue;
        }
        let found = if let Some(vendor) = catalog.vendor_id(current) {
            catalog
                .vendor_model_by_id(vendor, &printer_model)
                .and_then(|model| vendor_file(vendor, &model.bed_model))
        } else if !printer_model.is_empty() {
            catalog
                .vendor_model_by_name_last(&printer_model)
                .and_then(|(vendor, model)| vendor_file(vendor, &model.bed_model))
        } else {
            None
        };
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

fn selected_texture(
    catalog: &Catalog,
    position: usize,
    stored: &super::project_selection::PresetConfig,
) -> Option<BedFile> {
    let printer_model = raw_text(stored.0.get("printer_model"));
    if let Some(vendor) = catalog.vendor_id(position) {
        return catalog
            .vendor_model_by_id(vendor, &printer_model)
            .and_then(|model| vendor_file(vendor, &model.bed_texture));
    }
    if printer_model.is_empty() {
        return None;
    }
    catalog
        .vendor_model_by_name_or_id_last(&printer_model)
        .and_then(|(vendor, model)| vendor_file(vendor, &model.bed_texture))
}
