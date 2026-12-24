//! Print.cpp:1524-1556,1627-1692: nozzle-dependent height/width bounds.
use crate::print::nozzle_diameters::NozzleDiameters;
use crate::project::effective_config::{
    types::{BoundedProjectUsage, BoundedResolvedProjectConfig},
    usage,
};
use crate::project_slice::support_and_interface_widths;
use crate::{
    FloatOrPercent, ObjectOptions, OrcaInts, ProcessSupportStyle, ProcessSupportType,
    ProjectSettings, RegionOptions, SliceError,
};

const ORGANIC_SUPPORT_DIAMETER_EPSILON: f64 = 1e-4;

macro_rules! region_widths {
    ($region:expr) => {
        [
            $region.inner_wall_line_width,
            $region.outer_wall_line_width,
            $region.sparse_infill_line_width,
            $region.internal_solid_infill_line_width,
            $region.top_surface_line_width,
            $region.skin_infill_line_width,
            $region.skeleton_infill_line_width,
        ]
    };
}

pub(super) fn applied(
    resolved: &BoundedResolvedProjectConfig,
    is_bbl: bool,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let nozzle_diameters = NozzleDiameters {
        by_extruder: &settings.project.print.nozzle_diameter,
        filament_map: &resolved.applied_filament_map,
        is_bbl,
    };
    let nozzles = nozzle_bounds(
        settings,
        &resolved.applied_filament_map,
        &resolved.usage.supported_used_filaments,
    )?;
    for object in resolved
        .objects
        .iter()
        .filter(|object| !object.print_objects.is_empty())
    {
        check_organic_support(nozzle_diameters, &object.object)?;
        layer_heights(settings, &object.object, nozzles.0)?;
        object_widths(&object.object, nozzles)?;
        // Upstream iterates keys before regions, not regions before keys.
        for index in 0..7 {
            for region in &object.all_regions {
                width(
                    region_widths!(region)[index],
                    object.object.layer_height.0,
                    nozzles,
                )?;
            }
        }
        bridge_widths(nozzle_diameters, &object.object, &object.all_regions)?;
    }
    Ok(())
}

pub(super) fn flat_usage(settings: &ProjectSettings) -> BoundedProjectUsage {
    let object = ObjectOptions::from_base(&settings.process.object);
    let region = RegionOptions::from_base(&settings.process.region);
    usage::collect_usage(
        &[usage::ObjectUsageInput {
            object: &object,
            regions: std::slice::from_ref(&region),
            object_extruder: None,
            model_part_extruders: vec![None],
            layer_range_extruders: Vec::new(),
            has_brim_points: false,
        }],
        settings,
        settings.filament.gcode.filament_diameter.0.len(),
        &[],
    )
}

pub(super) fn flat_validate(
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
    check_organic_support(nozzle_diameters, &object)?;
    layer_heights(settings, &object, nozzles.0)?;
    object_widths(&object, nozzles)?;
    for value in region_widths!(region) {
        width(value, object.layer_height.0, nozzles)?;
    }
    bridge_widths(nozzle_diameters, &object, std::slice::from_ref(&region))?;
    Ok(())
}

fn nozzle_bounds(
    settings: &ProjectSettings,
    filament_map: &OrcaInts,
    used: &[usize],
) -> Result<(f64, f64), SliceError> {
    let mut minimum = f64::MAX;
    let mut maximum = 0.0_f64;
    for &filament in used {
        // Print.cpp:2565-2571 reads every used filament, a raw selection above the count
        // included, with get_at, which falls back to the first value (Config.hpp:676-680).
        let extruder = filament_map
            .0
            .get(filament)
            .or_else(|| filament_map.0.first())
            .ok_or_else(|| SliceError::InvalidInput("invalid filament_map".to_owned()))?
            .0;
        let diameter = usize::try_from(extruder)
            .ok()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| settings.project.print.nozzle_diameter.0.get(index))
            .ok_or_else(|| SliceError::InvalidInput("invalid nozzle_diameter".to_owned()))?;
        minimum = minimum.min(diameter.0);
        maximum = maximum.max(diameter.0);
    }
    Ok((minimum, maximum))
}

fn layer_heights(
    settings: &ProjectSettings,
    object: &ObjectOptions,
    minimum_nozzle: f64,
) -> Result<(), SliceError> {
    let first_layer_nozzle = if object.raft_layers.0 > 0 {
        let selector = if object.raft_layers.0 == 1 {
            object.support_interface_filament.0
        } else {
            object.support_filament.0
        };
        if selector == 0 {
            minimum_nozzle
        } else {
            // Print.cpp uses the filament index directly, without filament_map.
            // Config.hpp:624-628 get_at falls back to the first value, not the last.
            let diameters = &settings.project.print.nozzle_diameter.0;
            usize::try_from(i64::from(selector) - 1)
                .ok()
                .and_then(|index| diameters.get(index))
                .unwrap_or(&diameters[0])
                .0
        }
    } else {
        minimum_nozzle
    };
    if settings.process.print.initial_layer_print_height.0 > first_layer_nozzle {
        return Err(SliceError::InvalidInput(
            "Layer height cannot exceed nozzle diameter.".to_owned(),
        ));
    }
    if object.layer_height.0 > minimum_nozzle {
        return Err(SliceError::InvalidInput(
            "Layer height cannot exceed nozzle diameter.".to_owned(),
        ));
    }
    Ok(())
}

fn bridge_widths(
    nozzles: NozzleDiameters<'_>,
    object: &ObjectOptions,
    regions: &[RegionOptions],
) -> Result<(), SliceError> {
    let allow_thin = object.thick_bridges.0 && object.thick_internal_bridges.0;
    for region in regions {
        // PrintRegion.cpp:7-23, in Print.cpp:1675-1692 role order.
        for selector in [
            region.inner_wall_filament_id,
            region.sparse_infill_filament_id,
            region.internal_solid_filament_id,
            region.top_surface_filament_id,
        ] {
            // Print.cpp:2706 maps the filament to its extruder.
            let nozzle = nozzles.for_filament(selector.0);
            let width = match region.bridge_line_width {
                FloatOrPercent::Float(value) => value,
                FloatOrPercent::Percent(value) => nozzle * value.0 / 100.0,
            };
            if width <= 0.0 {
                continue;
            }
            if width > nozzle {
                return Err(SliceError::InvalidInput(
                    "Bridge line width must not exceed nozzle diameter".to_owned(),
                ));
            }
            if !allow_thin && width <= object.layer_height.0 {
                return Err(SliceError::InvalidInput("Line width too small".to_owned()));
            }
        }
    }
    Ok(())
}

fn has_support(object: &ObjectOptions) -> bool {
    object.enable_support.0 || object.enforce_support_layers.0 > 0 || object.raft_layers.0 > 0
}

fn check_organic_support(
    nozzles: NozzleDiameters<'_>,
    object: &ObjectOptions,
) -> Result<(), SliceError> {
    if !has_support(object) {
        return Ok(());
    }
    let is_tree = matches!(
        object.support_type,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
    );
    let organic = matches!(
        object.support_style,
        ProcessSupportStyle::Organic | ProcessSupportStyle::Default
    );
    if !is_tree || !organic {
        return Ok(());
    }
    let (base, interface) = support_and_interface_widths(nozzles, object, object.layer_height.0)?;
    let extrusion_width = f64::from(base.min(interface));
    if object.tree_support_tip_diameter.0 < extrusion_width - ORGANIC_SUPPORT_DIAMETER_EPSILON {
        return Err(SliceError::InvalidInput(
            "Organic support tree tip diameter must not be smaller than support material extrusion width."
                .to_owned(),
        ));
    }
    if object.tree_support_branch_diameter_organic.0
        < 2.0 * extrusion_width - ORGANIC_SUPPORT_DIAMETER_EPSILON
    {
        return Err(SliceError::InvalidInput(
            "Organic support branch diameter must not be smaller than 2x support material extrusion width."
                .to_owned(),
        ));
    }
    if object.tree_support_branch_diameter_organic.0 < object.tree_support_tip_diameter.0 {
        return Err(SliceError::InvalidInput(
            "Organic support branch diameter must not be smaller than support tree tip diameter."
                .to_owned(),
        ));
    }
    Ok(())
}

fn object_widths(object: &ObjectOptions, nozzles: (f64, f64)) -> Result<(), SliceError> {
    width(object.line_width, object.layer_height.0, nozzles)?;
    if has_support(object) {
        width(object.support_line_width, object.layer_height.0, nozzles)?;
    }
    Ok(())
}

fn width(
    value: FloatOrPercent,
    layer_height: f64,
    (minimum_nozzle, maximum_nozzle): (f64, f64),
) -> Result<(), SliceError> {
    let minimum_width = match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(value) => minimum_nozzle * value.0 / 100.0,
    };
    if minimum_width == 0.0 {
        return Ok(());
    }
    if minimum_width <= layer_height {
        return Err(SliceError::InvalidInput("Line width too small".to_owned()));
    }
    let maximum_width = match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(value) => maximum_nozzle * value.0 / 100.0,
    };
    if maximum_width > maximum_nozzle * 5.0 {
        return Err(SliceError::InvalidInput("Line width too large".to_owned()));
    }
    Ok(())
}
