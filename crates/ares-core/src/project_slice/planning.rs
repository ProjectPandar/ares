use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    project::effective_config::{
        candidates::z_shrinkage_compensation,
        types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
    },
};

use super::{
    belt::{BeltRotation, BeltSlice},
    bounds, capabilities, extruders, layers, parameters, profile,
};

pub(super) fn plan_project(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    scale: CoordinateScale,
    mut inspect_profile: impl FnMut(&ResolvedProjectObject, &parameters::SlicingParameters, &[f64]),
) -> Result<Vec<layers::PlannedPrintObject>, SliceError> {
    capabilities::validate(project.objects(), &resolved.objects)?;
    let object_extruders = extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    let rotation = BeltRotation::from_printer(&resolved.views.full.printer.remaining);
    let planar_shrinkage_z = rotation
        .is_none()
        .then(|| z_shrinkage_compensation(&resolved.views.full, resolved.logical_filament_count));
    let mut planned_objects = Vec::new();
    for (object_index, resolved_object) in resolved.objects.iter().enumerate() {
        if resolved_object.print_objects.is_empty() {
            continue;
        }
        let source = &project.objects()[resolved_object.source_object_index];
        let prepare = |height, shrinkage_z| -> Result<_, SliceError> {
            let parameters = parameters::slicing_parameters(
                &resolved.views.full,
                &resolved_object.object,
                height,
                shrinkage_z,
                &object_extruders[object_index],
            )?;
            let profile = profile::update_layer_height_profile(
                &parameters,
                source.layer_height_profile(),
                source.layer_config_ranges(),
            )?;
            Ok((parameters, profile))
        };
        let flat = planar_shrinkage_z
            .map(|factor| prepare(bounds::object_height(source)?, factor))
            .transpose()?;
        for (transform_index, group) in resolved_object.print_objects.iter().enumerate() {
            let belt_slice = rotation
                .map(|rotation| BeltSlice::new(rotation, source, group, scale))
                .transpose()?;
            let belt = belt_slice
                .map(|slice| prepare(slice.height, 1.0))
                .transpose()?;
            let (parameters, profile) = belt
                .as_ref()
                .or(flat.as_ref())
                .expect("group retains a layer profile");
            inspect_profile(resolved_object, parameters, profile);
            planned_objects.push(layers::plan_print_object(
                (resolved_object.source_object_index, transform_index),
                parameters,
                profile,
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
