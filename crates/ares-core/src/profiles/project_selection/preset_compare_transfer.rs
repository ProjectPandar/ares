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
    for key in ["printer_extruder_id", "printer_extruder_variant"] {
        if let Some(RawConfigValue::List(values)) = to.0.get(key).cloned() {
            let texts = values
                .into_iter()
                .map(|value| {
                    RawConfigValue::Text(match value {
                        RawConfigValue::Text(text) => text,
                        RawConfigValue::Number(number) => number.to_string(),
                        RawConfigValue::Flag(flag) => u8::from(flag).to_string(),
                        other => serde_json::to_string(&other).unwrap_or_default(),
                    })
                })
                .collect();
            to.0.insert(key.to_owned(), RawConfigValue::List(texts));
        }
    }
    Ok(to)
}
