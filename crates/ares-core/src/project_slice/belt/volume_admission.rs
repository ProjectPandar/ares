use super::{
    model_parts,
    support_admission::{admits_lateral_enforcer_pair, admits_support},
};
use crate::{
    OrcaFloat, ProcessPrintSequence, ProjectObject, ProjectVolume, ProjectVolumeType,
    RegionOptionOverrides,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

pub(super) fn admits_volumes(
    source: &ProjectObject,
    placements: usize,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
) -> bool {
    let volumes = source.volumes();
    let slots = resolved.logical_filament_count;
    let settings = &resolved.views.full;
    // PrintObjectSlice.cpp:482-513 partitions modifiers and subtracts cutters
    // independently of unused filament slots. Precise helpers use the same
    // sliced frame separately (SeamPlacer.cpp:2131-2141).
    let admits_unused_slot = volumes.len() >= 2
        && volumes.iter().all(|volume| {
            matches!(
                (placements, volume.volume_type()),
                (
                    _,
                    ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
                ) | (1, ProjectVolumeType::ParameterModifier)
            ) && !volume.mesh().triangles().is_empty()
        })
        && settings.project.print.nozzle_diameter.0.len() == 1
        && matches!(
            (slots, resolved.usage.supported_used_filaments.as_slice()),
            (2.., [slot]) if *slot < slots
        )
        && (placements == 1
            || (object.print_objects.len() == placements
                && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
                && admits_copy_overrides(volumes)));
    let admits_enforcer_pair = object.object.enable_support.0
        && volumes.len() == 3
        && volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::SupportEnforcer)
            .count()
            == 2
        && (placements == 1
            || (placements == 2
                && admits_lateral_enforcer_pair(
                    source,
                    settings.printer.remaining.belt_slice_rotation,
                )));
    // PrintObjectSlice.cpp:497-510 subtracts each negative region from the
    // preceding regions, and Support/SupportMaterial.cpp:1741-1762 adds
    // enforcer contacts independently, so one cutter with one enforcer on a
    // single placement is admitted beside the enforcer pair above.
    let admits_negative_enforcer = placements == 1
        && volumes.len() == 3
        && volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::NegativeVolume)
            .count()
            == 1
        && volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::SupportEnforcer)
            .count()
            == 1;
    let has_two_cutters_or_modifiers = volumes.len() == 3
        && volumes
            .iter()
            .filter(|volume| {
                matches!(
                    volume.volume_type(),
                    ProjectVolumeType::NegativeVolume | ProjectVolumeType::ParameterModifier
                )
            })
            .count()
            == 2;
    model_parts(source).next().is_some()
        && !volumes.iter().any(|volume| match volume.volume_type() {
            ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier => false,
            ProjectVolumeType::NegativeVolume => {
                // PrintObjectSlice.cpp:497–505 cuts each overlapping predecessor in order.
                let cuts_two_parts = volumes.len() == 3 && model_parts(source).count() == 2;
                placements == 1
                    && volumes.len() != 2
                    && !cuts_two_parts
                    && !has_two_cutters_or_modifiers
                    && !admits_negative_enforcer
            }
            annotation @ (ProjectVolumeType::SupportEnforcer
            | ProjectVolumeType::SupportBlocker) => {
                (volumes.len() != 2 && !admits_enforcer_pair && !admits_negative_enforcer)
                    || !admits_support(settings, &object.object, source, Some(annotation))
            }
        })
        && (volumes.len() <= 1
            || slots == 1
            || admits_unused_slot
            || (placements == 1 && admits_two_part_filaments(source, resolved, object)))
}

fn admits_two_part_filaments(
    source: &ProjectObject,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
) -> bool {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    // Print.cpp:689–714 collects model and region selectors even when the
    // explicit feature assignments in PrintObject.cpp:4378–4417 use one tool.
    resolved.logical_filament_count == 2
        && resolved.usage.supported_used_filaments == [0, 1]
        && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
        && settings.project.print.nozzle_diameter.0 == [OrcaFloat(0.4)]
        && settings.filament.gcode.filament_type.0 == ["PLA", "PLA"]
        && printer.printer_model.0 == "IdeaFormer IR3 V2"
        && printer.belt_slice_rotation == crate::BeltRotationAxis::X
        && !printer.enable_belt_purge_tower.0
        && !object.object.belt_purge_tower_object.0
        && !object.object.enable_support.0
        && !super::brim::enabled(settings, &object.object)
        && source.volumes().len() == 2
        && model_parts(source).count() == 2
        && !source.is_mm_painted(resolved.logical_filament_count)
        && source.volumes().iter().all(|volume| {
            let overrides = volume.region_overrides();
            *overrides
                == RegionOptionOverrides {
                    extruder: overrides.extruder,
                    ..Default::default()
                }
        })
}

fn admits_copy_overrides(volumes: &[ProjectVolume]) -> bool {
    let parts_only = volumes
        .iter()
        .all(|volume| volume.volume_type() == ProjectVolumeType::ModelPart);
    volumes.iter().all(|volume| {
        let overrides = volume.region_overrides();
        let mut allowed = RegionOptionOverrides::default();
        if parts_only {
            // PrintObject.cpp:4410-4419 applies each part's settings in every copy.
            allowed.wall_loops = overrides.wall_loops;
        }
        *overrides == allowed
    })
}
