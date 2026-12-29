//! `Print.cpp:1524-1556,1627-1692`: flat (non-object) validation.
use crate::{
    ObjectOptions, ProjectSettings, RegionOptions, SliceError,
    project::effective_config::{types::BoundedProjectUsage, usage},
};

use super::{
    LOCKED_ZAG_WIDTH_KEYS, NozzleDiameters, REGION_WIDTH_KEYS, WidthContext, bridge_widths,
    check_organic_support, layer_heights, locked_zag_widths, nozzle_bounds, object_widths,
    region_widths, width,
};

pub(in crate::print::validate) fn flat_usage(settings: &ProjectSettings) -> BoundedProjectUsage {
    let object = ObjectOptions::from_base(&settings.process.object);
    let region = RegionOptions::from_base(&settings.process.region);
    usage::collect_usage(
        &[usage::ObjectUsageInput {
            object: &object,
            regions: std::slice::from_ref(&region),
            object_extruder: None,
            volumes: None,
            layer_range_extruders: Vec::new(),
            has_brim_points: false,
        }],
        settings,
        settings.filament.gcode.filament_diameter.0.len(),
        &[],
    )
}

pub(in crate::print::validate) fn flat_validate(
    settings: &ProjectSettings,
    used: &BoundedProjectUsage,
    is_bbl: bool,
) -> Result<(), SliceError> {
    let nozzle_diameters = NozzleDiameters {
        by_extruder: &settings.project.print.nozzle_diameter,
        filament_map: &settings.project.gcode.filament_map,
        is_bbl,
    };
    let object = ObjectOptions::from_base(&settings.process.object);
    let region = RegionOptions::from_base(&settings.process.region);
    let nozzles = nozzle_bounds(
        settings,
        &settings.project.gcode.filament_map,
        &used.supported_used_filaments,
    )?;
    let context = WidthContext {
        settings,
        plate: 1,
        link: None,
    };
    check_organic_support(nozzle_diameters, &object, &context)?;
    layer_heights(settings, &object, nozzles.0, &context)?;
    object_widths(&object, nozzles, &context)?;
    for (value, key) in region_widths(&region).into_iter().zip(REGION_WIDTH_KEYS) {
        width(value, object.layer_height.0, nozzles, &context, Some(key))?;
    }
    if region.sparse_infill_pattern == crate::ProcessInfillPattern::LockedZag {
        for (value, key) in locked_zag_widths(&region)
            .into_iter()
            .zip(LOCKED_ZAG_WIDTH_KEYS)
        {
            width(value, object.layer_height.0, nozzles, &context, Some(key))?;
        }
    }
    bridge_widths(
        nozzle_diameters,
        &object,
        std::slice::from_ref(&region),
        &context,
    )?;
    Ok(())
}
