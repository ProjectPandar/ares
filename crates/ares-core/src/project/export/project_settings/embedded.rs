use crate::options::{format_number, json_deserialize::decode};
use crate::project::raw_settings::RawConfigValue;
use crate::{OptionValueKind, SliceError};

use super::super::deferred;
use super::{complete_preset_groups, write_raw};

pub(in crate::project::export) fn write_embedded(
    mut raw: crate::project::raw_settings::ProjectSettingsRaw,
    bbl_family: bool,
    overrides: &crate::ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    crate::project::load::normalize_embedded(&mut raw, &mut Vec::new());
    // OrcaSlicer.cpp:1893: the loaded filament count sizes the preset-group
    // columns (`:3204-3205`); an absent setting counts as zero slots.
    let filament_count = raw
        .get("filament_settings_id")
        .map_or(0, |value| match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(wire) => {
                decode(OptionValueKind::Strings, wire).map_or(0, |decoded| decoded.len())
            }
            _ => 0,
        });
    let (mut materialized, typed) = crate::project::load::materialize_embedded(raw, overrides)?;
    if typed.printer.remaining.printer_technology != crate::options::PrinterTechnology::Fff
        || typed.project.print.nozzle_diameter.0.len() > 1
    {
        return Err(deferred("expected a single-nozzle FFF machine"));
    }
    if !materialized.contains_key("flush_volumes_matrix") {
        materialized.insert_strings(
            "flush_volumes_matrix",
            &typed
                .project
                .print
                .flush_volumes_matrix
                .0
                .iter()
                .copied()
                .map(format_number)
                .collect::<Vec<_>>(),
        );
    }
    complete_preset_groups(&mut materialized, filament_count);
    if !materialized.contains_key("print_compatible_printers") {
        materialized.insert_strings(
            "print_compatible_printers",
            &typed.project.preset.print_compatible_printers.0,
        );
    }
    if bbl_family && !materialized.contains_key("upward_compatible_machine") {
        materialized.insert_strings(
            "upward_compatible_machine",
            &typed.printer.remaining.upward_compatible_machine.0,
        );
    }
    write_raw(&materialized, false)
}
