//! `Print.cpp:2441-2561`: wipe-tower/belt-purge checks and warnings.
use crate::{
    ObjectRef, PrintValidationKind, Project, ProjectSettings, SliceError, ValidationWarning,
    WarningLink,
    project::effective_config::{types::BoundedResolvedProjectConfig, usage::has_wipe_tower},
};

const EPSILON: f64 = 1e-4;
const DIAMETER_WARNING: &str = "Different nozzle diameters and different filament diameters may not work well when the prime tower is enabled. It's very experimental, so please proceed with caution.";

fn invalid(
    settings: &ProjectSettings,
    message: String,
    plate: u32,
    link: Option<WarningLink>,
) -> SliceError {
    SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message,
        plate_index: plate,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    }
}

fn get_at<T: Copy>(values: &[T], slot: usize) -> T {
    values
        .get(slot)
        .or_else(|| values.first())
        .expect("non-empty option vector")
        .to_owned()
}

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate: u32,
    warnings: &mut Vec<ValidationWarning>,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let objects: Vec<usize> = resolved
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| !object.print_objects.is_empty())
        .map(|(index, _)| index)
        .collect();
    if objects.is_empty() {
        return Ok(());
    }
    let filament_count = settings.filament.gcode.filament_diameter.0.len();
    let wipe_tower = has_wipe_tower(settings, filament_count);
    let purge_tower = settings.printer.remaining.belt_printer.0
        && settings.printer.remaining.enable_belt_purge_tower.0
        && !settings.process.print.spiral_mode.0
        && filament_count > 1
        && resolved
            .objects
            .iter()
            .any(|object| object.object.belt_purge_tower_object.0);
    if !wipe_tower && !purge_tower {
        return Ok(());
    }
    let extruders = &resolved.usage.supported_used_filaments;
    if let Some(&first_slot) = extruders.first() {
        let nozzles = &settings.project.print.nozzle_diameter.0;
        let diameters = &settings.filament.gcode.filament_diameter.0;
        let first_nozzle = get_at(nozzles, first_slot).0;
        let first_diameter = get_at(diameters, first_slot).0;
        for &slot in extruders {
            let nozzle = get_at(nozzles, slot).0;
            let diameter = get_at(diameters, slot).0;
            if nozzle - EPSILON > first_nozzle
                || nozzle + EPSILON < first_nozzle
                || ((diameter - first_diameter) / first_diameter).abs() > 0.1
            {
                warnings.push(ValidationWarning::from_check(
                    DIAMETER_WARNING,
                    Some("nozzle_diameter"),
                    None,
                ));
                break;
            }
        }
    }
    if wipe_tower {
        if !settings.printer.gcode.use_relative_e_distances.0 {
            return Err(invalid(
                settings,
                "The Wipe Tower is currently only supported with the relative extruder addressing (use_relative_e_distances=1).".to_owned(),
                plate,
                None,
            ));
        }
        if settings.process.print.ooze_prevention.0
            && settings.printer.gcode.single_extruder_multi_material.0
        {
            return Err(invalid(
                settings,
                "Ooze prevention is only supported with the wipe tower when 'single_extruder_multi_material' is off.".to_owned(),
                plate,
                None,
            ));
        }
    }
    if objects.len() > 1 {
        let base = crate::project_slice::tower_slicing_parameters(project, resolved, objects[0])?;
        let has_custom = objects.iter().any(|&index| {
            let source = &project.objects()[resolved.objects[index].source_object_index];
            !source.layer_height_profile().is_empty() || !source.layer_config_ranges().is_empty()
        });
        let mut profiles: Vec<Vec<f64>> = Vec::with_capacity(objects.len());
        let mut tallest = 0usize;
        for (position, &index) in objects.iter().enumerate() {
            let (parameters, profile) =
                crate::project_slice::tower_slicing_parameters(project, resolved, index)?;
            if position > 0 {
                let source = &project.objects()[resolved.objects[index].source_object_index];
                validate_object_layering(
                    settings,
                    plate,
                    &base.0,
                    &parameters,
                    ObjectRef::from_object(source),
                )?;
            }
            if position > 0 && has_custom && taller_profile(&profile, &profiles[tallest]) {
                tallest = position;
            }
            profiles.push(profile);
        }
        if has_custom {
            validate_variable_layer_height(settings, plate, &profiles, tallest)?;
        }
    }
    Ok(())
}

fn validate_object_layering(
    settings: &ProjectSettings,
    plate: u32,
    base: &crate::project_slice::parameters::SlicingParameters,
    parameters: &crate::project_slice::parameters::SlicingParameters,
    object: ObjectRef,
) -> Result<(), SliceError> {
    if (parameters.first_print_layer_height() - base.first_print_layer_height()).abs() > EPSILON
        || (parameters.layer_height() - base.layer_height()).abs() > EPSILON
    {
        return Err(invalid(
            settings,
            "A prime tower requires that all objects have the same layer height.".to_owned(),
            plate,
            Some(WarningLink::object_option(
                object.clone(),
                "initial_layer_print_height",
            )),
        ));
    }
    if parameters.raft_layers() != base.raft_layers() {
        return Err(invalid(
            settings,
            "A prime tower requires that all objects are printed over the same number of raft layers.".to_owned(),
            plate,
            Some(WarningLink::object_option(object.clone(), "raft_layers")),
        ));
    }
    if !base.equal_layering(parameters) {
        return Err(invalid(
            settings,
            "A prime tower requires that all objects are sliced with the same layer height."
                .to_owned(),
            plate,
            Some(WarningLink::object(object)),
        ));
    }
    Ok(())
}

fn taller_profile(candidate: &[f64], tallest: &[f64]) -> bool {
    candidate.len() >= 2
        && tallest.len() >= 2
        && candidate[candidate.len() - 2] > tallest[tallest.len() - 2]
}

fn validate_variable_layer_height(
    settings: &ProjectSettings,
    plate: u32,
    profiles: &[Vec<f64>],
    tallest: usize,
) -> Result<(), SliceError> {
    let tallest_profile = &profiles[tallest];
    for profile in profiles {
        let mut i = 0;
        while i < profile.len() && i < tallest_profile.len() {
            if (profile[i] - tallest_profile[i]).abs() > 0.5 * EPSILON {
                return Err(invalid(
                    settings,
                    "The prime tower is only supported if all objects have the same variable layer height.".to_owned(),
                    plate,
                    None,
                ));
            }
            i += 1;
        }
    }
    Ok(())
}
