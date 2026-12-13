use super::brim;
use super::{painted_support, remap_axes, sequential_admission, volume_admission};
use crate::project_slice::belt::filament_admission::{
    admits_independent_heads, admits_multiple_filaments,
};
use crate::project_slice::belt::support_admission::{
    admits_modifier_manual, admits_negative_manual, admits_support_style, tree_support_layouts,
};
use crate::{
    BeltRotationAxis, PrintValidationKind, ProcessBrimType, ProcessDraftShield,
    ProcessPrintSequence, ProcessSupportStyle, ProcessSupportType, Project, ProjectVolumeType,
    SliceError, project::effective_config::types::BoundedResolvedProjectConfig,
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
    for object in objects.clone() {
        let source = &project.objects()[object.source_object_index];
        if !volume_admission::admits_volumes(source, placements, resolved, object) {
            return Err(unsupported("volumes"));
        }
    }
    if resolved
        .usage
        .supported_used_filaments
        .iter()
        .any(|&slot| slot >= slots)
    {
        return Err(unsupported("materials"));
    }
    let validation_error = |message: &str| SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message: message.to_owned(),
        plate_index: project.first_plate_id(),
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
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
    if print.print_sequence == ProcessPrintSequence::ByObject
        && !sequential_admission::admits(marked_count)
    {
        return Err(unsupported("instances"));
    }
    let active_purge = purge_enabled && slots > 1 && marked_count == 1;
    let lone_prism = active_purge && placements == 1;
    let purge_with_models = active_purge && !lone_prism;
    if slots > 1 {
        let independent_heads = settings.project.print.nozzle_diameter.0.len() == 2
            && !active_purge
            && admits_independent_heads(project, resolved)?;
        for object in objects
            .clone()
            .filter(|object| !purge_with_models || !object.object.belt_purge_tower_object.0)
        {
            let source = &project.objects()[object.source_object_index];
            // BeltPurge.cpp:109–123,170–183 leaves a lone prism intact without a tool change.
            if lone_prism
                && (resolved.usage.supported_used_filaments.len() != 1
                    || !project.curr_plate_custom_gcodes().gcodes.is_empty()
                    || object.object.enable_support.0
                    || !source.layer_height_profile().is_empty()
                    || !source.layer_config_ranges().is_empty())
            {
                return Err(unsupported("active_purge"));
            }
            if !independent_heads && !admits_multiple_filaments(project, resolved, source) {
                return Err(unsupported("materials"));
            }
        }
    }
    if objects.clone().any(|o| o.object.raft_layers.0 > 0) {
        let message = "Raft is not compatible with belt printer mode.";
        return Err(validation_error(message));
    }

    let support_brim = brim::admits_support_brim(resolved, objects.clone());
    // Print.cpp:857-868: only an X/Y rotation tilts the belt floor.
    let tilted_belt = matches!(
        settings.printer.remaining.belt_slice_rotation,
        BeltRotationAxis::X | BeltRotationAxis::Y
    );
    for object in objects.clone() {
        let options = &object.object;
        let source = &project.objects()[object.source_object_index];
        // The volume checks above already validate the support mode of annotated objects.
        let annotated = source.volumes().iter().any(|volume| {
            matches!(
                volume.volume_type(),
                ProjectVolumeType::SupportEnforcer | ProjectVolumeType::SupportBlocker
            )
        });
        let admits_placements = match (options.support_type, options.support_style) {
            (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::Default | ProcessSupportStyle::TreeStrong,
            ) => true,
            (
                ProcessSupportType::NormalManual,
                ProcessSupportStyle::Default
                | ProcessSupportStyle::Grid
                | ProcessSupportStyle::Snug,
            ) => true,
            (ProcessSupportType::NormalAuto, _)
            | (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::TreeHybrid
                | ProcessSupportStyle::Organic
                | ProcessSupportStyle::TreeSlim,
            ) => slots == 1,
            _ => false,
        };
        if placements > 1 && options.enable_support.0 && !annotated && !admits_placements {
            return Err(unsupported("multi_placement_support"));
        }
        let (hybrid_landing_layout, organic_layout) =
            tree_support_layouts(resolved, object, source, placements);
        let ordinary_multipart_grid = options.support_type == ProcessSupportType::NormalAuto
            && options.support_style == ProcessSupportStyle::Grid
            && source.volumes().len() > 1
            && source
                .volumes()
                .iter()
                .all(|volume| volume.volume_type() == ProjectVolumeType::ModelPart);
        let admits_manual_volume = admits_negative_manual(placements, options, source)
            || admits_modifier_manual(placements, options, source);
        if options.enable_support.0
            && !annotated
            && (source.volumes().len() != 1 && !ordinary_multipart_grid && !admits_manual_volume
                || (options.support_type != ProcessSupportType::NormalManual
                    && !admits_support_style(options, None, hybrid_landing_layout, organic_layout))
                || !painted_support::admits(
                    resolved,
                    object,
                    source,
                    painted_support::Layout {
                        placements,
                        support_brim,
                        organic_layout,
                    },
                )
                || (tilted_belt && !support_brim && brim::enabled(settings, options)))
        {
            return Err(unsupported("support"));
        }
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
            .any(|object| brim::enabled(settings, &object.object))
        {
            return Err(validation_error(
                "Brim is not compatible with spiral vase mode on a belt printer. Disable one of them.",
            ));
        }
        if objects.clone().any(|object| object.object.enable_support.0) {
            return Err(unsupported("spiral_mode"));
        }
        crate::print::validate::validate_spiral_copies(resolved, project.first_plate_id())?;
    }
    let two_slot_outer_brim = placements == 2
        && slots == 2
        && resolved.usage.supported_used_filaments.len() == 2
        && !purge_enabled;
    let idle_slot_auto_brim = placements == 2
        && slots == 2
        && resolved.usage.supported_used_filaments.len() == 1
        && !purge_enabled
        && objects.clone().all(|owner| {
            let options = &owner.object;
            options.brim_type == ProcessBrimType::AutoBrim
                && options.brim_width.0 > 0.0
                && brim::enabled(settings, options)
                && options.enforce_support_layers.0 == 0
        });
    if placements > 1
        && !support_brim
        && !brim::admits_placements(
            settings,
            slots,
            two_slot_outer_brim,
            idle_slot_auto_brim,
            objects.clone(),
        )
    {
        return Err(unsupported("multi_placement_brim"));
    }
    let angle = printer.belt_slice_rotation_angle.0;
    // Finite half turns slice upstream (`BeltTransform.cpp:99-105`); the
    // machine-frame tilt is inactive there (`MachineFrameTransform.cpp:35-39`).
    if !angle.is_finite() {
        return Err(unsupported("belt_slice_rotation"));
    }

    let [x, y, z] = remap_axes(printer).map(|(index, _)| index);
    if x == y || x == z || y == z {
        return Err(unsupported("gcode_remap"));
    }
    Ok(())
}
