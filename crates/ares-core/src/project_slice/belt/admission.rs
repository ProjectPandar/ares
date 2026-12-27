use super::brim;
use super::volume_admission;
use crate::{
    PrintValidationKind, ProcessDraftShield, Project, SliceError,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

fn unsupported(feature: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(format!("belt_printer: {feature}"))
}

pub fn admit(project: &Project, resolved: &BoundedResolvedProjectConfig) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    if !printer.belt_printer.0 {
        return Ok(());
    }
    let objects = resolved
        .objects
        .iter()
        .filter(|object| !object.print_objects.is_empty());
    let placements = objects
        .clone()
        .map(|object| object.print_objects.len())
        .sum::<usize>();
    if placements == 0 {
        // Leave the no-printable-placements result to the applied plate check.
        return Ok(());
    }
    let slots = resolved.logical_filament_count;
    let distinct_parts = slots > 1
        && objects.clone().nth(1).is_some()
        && objects.clone().all(|object| {
            let source = &project.objects()[object.source_object_index];
            volume_admission::admits_distinct_parts(source, object)
        });
    for object in objects.clone() {
        let source = &project.objects()[object.source_object_index];
        if !volume_admission::admits_volumes(source, placements, resolved, object, distinct_parts) {
            return Err(unsupported("volumes"));
        }
    }
    let validation_error = |message: &str| SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message: message.to_owned(),
        plate_index: project.first_plate_id(),
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(None)),
    };
    // PrintApply.cpp:1956–1959 separates belt copies for the Print.cpp:2304–2309 count.
    let marked_count = objects
        .clone()
        .filter(|object| object.object.belt_purge_tower_object.0)
        .map(|object| object.print_objects.len())
        .sum::<usize>();
    let purge_enabled = printer.enable_belt_purge_tower.0;
    if purge_enabled && marked_count > 1 {
        return Err(validation_error(
            "The project contains multiple managed belt purge towers. Reload the plate or toggle the belt purge tower off and on to regenerate it.",
        ));
    }
    let print = &settings.process.print;
    if objects.clone().any(|o| o.object.raft_layers.0 > 0) {
        let message = "Raft is not compatible with belt printer mode.";
        return Err(validation_error(message));
    }

    if print.draft_shield != ProcessDraftShield::Disabled {
        return Err(validation_error(
            "Draft shield is not compatible with belt printer mode.",
        ));
    }
    if print.spiral_mode.0 {
        // Print::validate queries PrintObject::has_belt_brim before the vase checks.
        if objects
            .clone()
            .any(|object| brim::has_belt_brim(settings, &object.object))
        {
            return Err(validation_error(
                "Brim is not compatible with spiral vase mode on a belt printer. Disable one of them.",
            ));
        }
    }
    let angle = printer.belt_slice_rotation_angle.0;
    // Finite half turns slice upstream (`BeltTransform.cpp:99-105`); the
    // machine-frame tilt is inactive there (`MachineFrameTransform.cpp:35-39`).
    if !angle.is_finite() {
        return Err(unsupported("belt_slice_rotation"));
    }

    Ok(())
}
