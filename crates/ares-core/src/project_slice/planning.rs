use crate::{
    Project, ProjectObject, SliceError,
    geometry::CoordinateScale,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

use super::{
    belt::{BeltRotation, BeltSlice},
    bounds, capabilities, extruders, layers, parameters, profile,
};

pub(super) fn plan_project(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    scale: CoordinateScale,
    mut inspect_profile: impl FnMut(
        &ResolvedProjectObject,
        &ProjectObject,
        &parameters::SlicingParameters,
        &[f64],
    ),
) -> Result<Vec<layers::PlannedPrintObject>, SliceError> {
    capabilities::validate(project.objects(), &resolved.objects)?;
    let object_extruders = extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    let rotation = BeltRotation::from_printer(&resolved.views.full.printer.remaining);
    let planar_shrinkage_z = rotation.is_none().then_some(resolved.shrinkage_z);
    let mut planned_objects = Vec::new();
    for (object_index, resolved_object) in resolved.objects.iter().enumerate() {
        if resolved_object.print_objects.is_empty() {
            continue;
        }
        let source = &project.objects()[resolved_object.source_object_index];
        let prepare = |schedule_source: &ProjectObject,
                       height: f64,
                       shrinkage_z: f64|
         -> Result<_, SliceError> {
            let parameters = parameters::slicing_parameters(
                &resolved.views.full,
                &resolved_object.object,
                height,
                shrinkage_z,
                &object_extruders[object_index],
            )?;
            let profile = profile::update_layer_height_profile(
                &parameters,
                schedule_source.layer_height_profile(),
                schedule_source.layer_config_ranges(),
            )?;
            Ok((parameters, profile))
        };
        for (transform_index, group) in resolved_object.print_objects.iter().enumerate() {
            let schedule_source =
                resolved_object.schedule_source(transform_index, project.objects());
            let belt_slice = rotation
                .map(|rotation| BeltSlice::new(rotation, source, group, scale))
                .transpose()?;
            let (parameters, profile) = match belt_slice.as_ref() {
                Some(slice) => prepare(schedule_source, slice.height, 1.0)?,
                None => prepare(
                    schedule_source,
                    bounds::object_height(schedule_source)?,
                    planar_shrinkage_z.expect("non-belt group retains planar shrinkage"),
                )?,
            };
            inspect_profile(resolved_object, schedule_source, &parameters, &profile);
            planned_objects.push(layers::plan_print_object(
                (resolved_object.source_object_index, transform_index),
                &parameters,
                &profile,
                layers::LayerPlanOptions {
                    precise_z_height: resolved_object.object.precise_z_height.0,
                    zaa_min_z: zaa_min_z(resolved_object),
                    belt_slice,
                },
            )?);
        }
    }
    Ok(planned_objects)
}

fn zaa_min_z(object: &ResolvedProjectObject) -> Option<f64> {
    // PrintObjectSlice.cpp:24-47 and Print.hpp:423-424 include all printing regions.
    object
        .all_regions
        .iter()
        .filter(|region| region.zaa_enabled.0)
        .map(|region| region.zaa_min_z.0)
        .reduce(f64::min)
}
