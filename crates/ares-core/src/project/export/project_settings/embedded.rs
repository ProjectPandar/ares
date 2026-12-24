use super::super::deferred;
use crate::SliceError;
use crate::options::format_number;

use super::{
    complete_preset_groups, complete_print_compatible_printers, normalize_export_settings,
    resize_flush_vectors, write_raw,
};

pub(in crate::project::export) fn write_embedded(
    mut raw: crate::project::raw_settings::ProjectSettingsRaw,
    bbl_family: bool,
    overrides: &crate::ConfigOverrides,
    filament_count: usize,
    uptodate: bool,
) -> Result<Vec<u8>, SliceError> {
    crate::project::load::normalize_embedded(&mut raw, &mut Vec::new());
    // OrcaSlicer.cpp:1823,1893,2528-2529: a bbl-family file seeds
    // `filament_count` from its embedded preset ids before the CLI files.
    let saved_count = if bbl_family {
        raw.get("filament_settings_id")
            .map(crate::project::raw_settings::RawConfigValue::len)
            .unwrap_or(0)
    } else {
        0
    };
    let count = if saved_count == 0 {
        filament_count
    } else {
        saved_count
    };
    let (mut materialized, typed) = crate::project::load::materialize_embedded(raw, overrides)?;
    // OrcaSlicer.cpp:4276–4284 validates before every export action.
    typed.validate_loaded_config(&materialized, true)?;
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
    let project_filament_count = materialized
        .get("filament_colour")
        .map(crate::project::raw_settings::RawConfigValue::len)
        .unwrap_or(0);
    let extruder_count = materialized
        .get("nozzle_diameter")
        .map(crate::project::raw_settings::RawConfigValue::len)
        .unwrap_or(1);
    resize_flush_vectors(&mut materialized, project_filament_count, extruder_count);
    complete_preset_groups(&mut materialized, count);
    if uptodate {
        materialized.resize_refreshed_self_index(count);
    }
    complete_print_compatible_printers(&mut materialized, &typed);
    if bbl_family && !materialized.contains_key("upward_compatible_machine") {
        materialized.insert_strings(
            "upward_compatible_machine",
            &typed.printer.remaining.upward_compatible_machine.0,
        );
    }
    normalize_export_settings(&mut materialized);
    write_raw(&materialized)
}
