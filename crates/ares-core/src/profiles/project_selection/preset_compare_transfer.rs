//! Compare-dialog Transfer (`Tab::transfer_options`, `Tab.cpp:8235-8261`): copy the selected
//! whole option values from the left preset config onto the right preset config.

use super::{
    PresetConfig, PresetRef,
    preset_editor::spec,
    preset_transfer::{edited_config, resize_printer_extruders, variant_count},
};
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, ProfileKind, SliceError};

pub struct PresetTransferOptions<'a> {
    pub source: PresetRef<'a>,
    pub source_overrides: &'a ConfigOverrides,
    pub destination: PresetRef<'a>,
    pub destination_overrides: &'a ConfigOverrides,
    pub options: &'a [String],
}

pub fn preset_transfer_options(
    catalog_json: &str,
    request: PresetTransferOptions<'_>,
) -> Result<PresetConfig, SliceError> {
    let kind = spec(request.source.kind)?;
    let (_, from) = edited_config(catalog_json, request.source, request.source_overrides)?;
    let (_, mut to) = edited_config(
        catalog_json,
        request.destination,
        request.destination_overrides,
    )?;
    if kind.kind == ProfileKind::Machine
        && request.options.iter().any(|key| key == "extruders_count")
    {
        let count = variant_count(from.0.get("nozzle_diameter"));
        resize_printer_extruders(&mut to, count)?;
    }
    for key in request.options {
        if key == "extruders_count" {
            continue;
        }
        if let Some(value) = from.0.get(key) {
            to.0.insert(key.clone(), value.clone());
        }
    }
    // `resize_printer_extruders` returns typed numbers; overrides carry these two as texts.
    for key in ["printer_extruder_id", "printer_extruder_variant"] {
        if let Some(RawConfigValue::List(values)) = to.0.get_mut(key) {
            text_numbers(values);
        }
    }
    Ok(to)
}

fn text_numbers(values: &mut [RawConfigValue]) {
    for value in values {
        let RawConfigValue::Number(number) = value else {
            continue;
        };
        *value = RawConfigValue::Text(number.to_string());
    }
}
