use crate::{Project, SliceError, project::effective_config::types::BoundedResolvedProjectConfig};

use super::{belt, bounds, extruders, parameters, profile};

pub(crate) fn validate_belt_printer(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<(), SliceError> {
    belt::admit(project, resolved)
}

pub(crate) fn tower_slicing_parameters(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    index: usize,
) -> Result<(parameters::SlicingParameters, Vec<f64>), SliceError> {
    let object = &resolved.objects[index];
    let source = &project.objects()[object.source_object_index];
    let object_extruders = extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    let height = bounds::object_height(source)?;
    let slicing = parameters::slicing_parameters(
        &resolved.views.full,
        &object.object,
        height,
        resolved.shrinkage_z,
        &object_extruders[index],
    )?;
    let profile = profile::update_layer_height_profile(
        &slicing,
        source.layer_height_profile(),
        source.layer_config_ranges(),
    )?;
    Ok((slicing, profile))
}
