//! Print.cpp:2365–2439: validate object-layer upper bounds and Organic tree profiles.

use crate::{
    PrintValidationKind, ProcessSupportStyle, ProcessSupportType, Project, ProjectSettings,
    SliceError,
    project::effective_config::{
        candidates::z_shrinkage_compensation,
        types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
    },
};

use super::layers::PlannedPrintObject;

const EPSILON: f64 = 1e-4;

pub(crate) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_index: u32,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let height = settings.printer.remaining.printable_height.0;
    super::belt::admit(project, resolved)?;
    let belt = settings.printer.remaining.belt_printer.0;
    if belt {
        validate_belt_height(project, resolved, (plate_index, height + EPSILON))?;
        if !resolved
            .objects
            .iter()
            .any(|object| checks_organic_profile(project, object))
        {
            return Ok(());
        }
    }
    let scale = crate::geometry::CoordinateScale::from_printable_area(
        &settings.printer.remaining.printable_area,
    );
    let mut variable_organic_profile = false;
    let objects =
        super::planning::plan_project(project, resolved, scale, |object, params, profile| {
            variable_organic_profile |= checks_organic_profile(project, object)
                && !profile.is_empty()
                && !super::profile::is_fixed(params, profile);
        })?;
    if !belt {
        validate_generated_height(project, settings, plate_index, height, &objects)?;
    }
    if variable_organic_profile {
        return Err(layer_error(
            settings,
            plate_index,
            "Variable layer height is not supported with Organic supports.".to_owned(),
        ));
    }
    Ok(())
}

fn checks_organic_profile(project: &Project, resolved: &ResolvedProjectObject) -> bool {
    let object = &resolved.object;
    let source = &project.objects()[resolved.source_object_index];
    // Print.cpp:2429–2439 makes this an object-local guard, not a plate-wide support rule.
    let has_support_material =
        object.enable_support.0 || object.enforce_support_layers.0 > 0 || object.raft_layers.0 > 0;
    !resolved.print_objects.is_empty()
        && has_support_material
        && matches!(
            object.support_type,
            ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
        )
        && matches!(
            object.support_style,
            ProcessSupportStyle::Organic | ProcessSupportStyle::Default
        )
        && (!source.layer_height_profile().is_empty() || !source.layer_config_ranges().is_empty())
}

fn validate_generated_height(
    project: &Project,
    settings: &ProjectSettings,
    plate_index: u32,
    height: f64,
    objects: &[PlannedPrintObject],
) -> Result<(), SliceError> {
    // Unlike BuildVolume's sentinel, zero stays literal here.
    for object in objects {
        let Some(last) = object.layers.last() else {
            continue;
        };
        // Print.cpp:2387–2405 uses the compensated schedule with the raft offset.
        if last.print_z <= height + EPSILON {
            continue;
        }
        let parameters = &object.slicing_parameters;
        let name = project.objects()[object.source_object_index].name();
        let message = if parameters.object_shrinkage_compensation_z != 1.0
            && parameters.object_print_z_uncompensated_max <= height + EPSILON
        {
            format!(
                "While the object {name} itself fits the build volume, it exceeds the maximum build volume height because of material shrinkage compensation."
            )
        } else if last.print_z - 0.5 * last.height <= height + EPSILON {
            format!(
                "While the object {name} itself fits the build volume, its last layer exceeds the maximum build volume height. You might want to reduce the size of your model or change current print settings and retry."
            )
        } else {
            format!("The object {name} exceeds the maximum build volume height.")
        };
        return Err(layer_error(settings, plate_index, message));
    }
    Ok(())
}

fn validate_belt_height(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    (plate_index, limit): (u32, f64),
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    // Print.cpp:2365–2422 compares the model's unrotated maximum Z.
    let shrinkage = z_shrinkage_compensation(settings, resolved.logical_filament_count);
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        let max_z = super::bounds::object_height(source)?;
        if max_z * shrinkage > limit {
            let name = source.name();
            let message = if shrinkage != 1. && max_z <= limit {
                format!(
                    "While the object {name} itself fits the build volume, it exceeds the maximum build volume height because of material shrinkage compensation."
                )
            } else {
                format!("The object {name} exceeds the maximum build volume height.")
            };
            return Err(layer_error(settings, plate_index, message));
        }
    }
    Ok(())
}

fn layer_error(settings: &ProjectSettings, plate_index: u32, message: String) -> SliceError {
    SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message,
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}
