use crate::{ProjectSettings, SliceError};

use super::{ValidatedMaterializedProject, invalid_option};

// Check source entry ranges before materialization rewrites the slots. Upstream
// assigns 1 to every logical entry once the refreshed machine has a single
// extruder (OrcaSlicer.cpp:6973-6980), so that case is normalized rather than
// refused. Length remains grow-only.
pub(super) fn validate_source_filament_map_entries(
    settings: &ProjectSettings,
) -> Result<(), SliceError> {
    let physical_extruder_count = settings.project.print.nozzle_diameter.0.len();
    // OrcaSlicer.cpp:6977-6980 resets every slot for a single extruder, and
    // `options/project_variants.rs:195-216` applies that reset in the
    // materialization this check precedes, so an entry naming another extruder
    // is rewritten there.
    if physical_extruder_count == 1 {
        return Ok(());
    }
    let filament_map = &settings.project.gcode.filament_map.0;
    if filament_map
        .iter()
        .any(|entry| entry.0 <= 0 || entry.0 as usize > physical_extruder_count)
    {
        return Err(invalid_option("filament_map"));
    }
    Ok(())
}

pub(super) fn validate(
    settings: &ProjectSettings,
) -> Result<ValidatedMaterializedProject, SliceError> {
    let physical_extruder_count = settings.project.print.nozzle_diameter.0.len();
    if physical_extruder_count == 0 {
        return Err(invalid_option("nozzle_diameter"));
    }
    validate_minimum_len(
        "min_layer_height",
        settings.project.print.min_layer_height.0.len(),
        1,
    )?;
    validate_minimum_len(
        "max_layer_height",
        settings.project.print.max_layer_height.0.len(),
        1,
    )?;

    let logical_filament_count = settings.filament.gcode.filament_diameter.0.len();
    if logical_filament_count == 0 {
        return Err(invalid_option("filament_diameter"));
    }

    let filament_map = &settings.project.gcode.filament_map.0;
    // OrcaSlicer.cpp:6975-6980 only grows and resets the loaded filaments' slots.
    if filament_map
        .get(..logical_filament_count)
        .is_none_or(|slots| {
            slots
                .iter()
                .any(|entry| entry.0 <= 0 || entry.0 as usize > physical_extruder_count)
        })
    {
        return Err(invalid_option("filament_map"));
    }

    let filament = &settings.filament;
    validate_minimum_len(
        "filament_ironing_flow",
        filament.region.filament_ironing_flow.len(),
        logical_filament_count,
    )?;
    validate_minimum_len(
        "filament_ironing_spacing",
        filament.region.filament_ironing_spacing.len(),
        logical_filament_count,
    )?;
    validate_minimum_len(
        "filament_ironing_inset",
        filament.region.filament_ironing_inset.len(),
        logical_filament_count,
    )?;
    validate_minimum_len(
        "filament_ironing_speed",
        filament.region.filament_ironing_speed.len(),
        logical_filament_count,
    )?;
    validate_minimum_len(
        "filament_shrink",
        filament.print.filament_shrink.0.len(),
        logical_filament_count,
    )?;
    validate_minimum_len(
        "filament_shrinkage_compensation_z",
        filament.print.filament_shrinkage_compensation_z.0.len(),
        logical_filament_count,
    )?;

    Ok(ValidatedMaterializedProject {
        physical_extruder_count,
        logical_filament_count,
    })
}

fn validate_minimum_len(key: &str, actual: usize, _required: usize) -> Result<(), SliceError> {
    if actual == 0 {
        return Err(invalid_option(key));
    }
    Ok(())
}
