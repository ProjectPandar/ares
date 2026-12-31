//! Compare-dialog Transfer (`Tab::transfer_options`, `Tab.cpp:8235-8261`): copy the selected
//! whole option values from the left preset config onto the right preset config.

use super::{
    PresetConfig, PresetRef,
    preset_editor::spec,
    preset_transfer::{edited_config, resize_printer_extruders, variant_count},
};
use crate::{ConfigOverrides, ProfileKind, SliceError};

pub fn preset_transfer_options(
    catalog_json: &str,
    source: PresetRef<'_>,
    source_overrides: &ConfigOverrides,
    destination: PresetRef<'_>,
    destination_overrides: &ConfigOverrides,
    options: &[String],
) -> Result<PresetConfig, SliceError> {
    let kind = spec(source.kind)?;
    let (_, from) = edited_config(catalog_json, source, source_overrides)?;
    let (_, mut to) = edited_config(catalog_json, destination, destination_overrides)?;
    if kind.kind == ProfileKind::Machine && options.iter().any(|key| key == "extruders_count") {
        let count = variant_count(from.0.get("nozzle_diameter"));
        resize_printer_extruders(&mut to, count)?;
    }
    for key in options {
        if key == "extruders_count" {
            continue;
        }
        if let Some(value) = from.0.get(key) {
            to.0.insert(key.clone(), value.clone());
        }
    }
    Ok(to)
}
