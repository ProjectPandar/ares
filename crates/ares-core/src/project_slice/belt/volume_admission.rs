use super::{
    model_parts,
    support_admission::{admits_lateral_enforcer_pair, admits_support, lateral_placement_frame},
};
use crate::{
    ProcessPrintSequence, ProjectObject, ProjectVolume, ProjectVolumeType, RegionOptionOverrides,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

pub(super) fn admits_distinct_parts(
    source: &ProjectObject,
    object: &ResolvedProjectObject,
) -> bool {
    // PrintApply.cpp:1956-1959 creates one belt print object per printable instance of this source.
    let placements = source
        .instances()
        .iter()
        .filter(|instance| instance.is_printable())
        .count();
    object.print_objects.len() == placements
        && !object.object.enable_support.0
        && !object.object.belt_purge_tower_object.0
        && source.volumes().iter().all(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart
                && !volume.mesh().triangles().is_empty()
                && *volume.region_overrides() == RegionOptionOverrides::default()
        })
}

pub(super) fn admits_volumes(
    source: &ProjectObject,
    placements: usize,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
    distinct_parts: bool,
) -> bool {
    let volumes = source.volumes();
    let slots = resolved.logical_filament_count;
    let settings = &resolved.views.full;
    // PrintObjectSlice.cpp:482-513 partitions modifiers and subtracts cutters
    // independently of unused filament slots. Precise helpers use the same
    // sliced frame separately (SeamPlacer.cpp:2131-2141).
    let admits_unused_slot = volumes.len() >= 2
        && volumes.iter().all(|volume| {
            let allowed = match volume.volume_type() {
                ProjectVolumeType::ModelPart
                | ProjectVolumeType::NegativeVolume
                | ProjectVolumeType::ParameterModifier => true,
                annotation @ (ProjectVolumeType::SupportBlocker
                | ProjectVolumeType::SupportEnforcer) => {
                    admits_spare_slot_annotation(source, placements, resolved, object, annotation)
                }
            };
            allowed && !volume.mesh().triangles().is_empty()
        })
        && settings.project.print.nozzle_diameter.0.len() == 1
        && matches!(
            (slots, resolved.usage.supported_used_filaments.as_slice()),
            (2.., [slot]) if *slot < slots
        )
        && (placements == 1
            || match settings.process.print.print_sequence {
                ProcessPrintSequence::ByLayer => {
                    distinct_parts
                        || (object.print_objects.len() == placements
                            && admits_copy_overrides(volumes))
                }
                ProcessPrintSequence::ByObject => {
                    // GCode.cpp:4641–4652,4710–4716 prints each instance's layers in turn.
                    object.print_objects.len() == placements
                        && admits_distinct_parts(source, object)
                        && object.object.enforce_support_layers.0 == 0
                        && object.object.raft_layers.0 == 0
                        && !super::brim::has_belt_brim(settings, &object.object)
                        && !settings.printer.remaining.enable_belt_purge_tower.0
                }
            });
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
    let all_model_and_negative = volumes.iter().all(|volume| {
        matches!(
            volume.volume_type(),
            ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
        )
    });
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
                    && !all_model_and_negative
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
            || (placements == 1 && admits_independent_parts(source, resolved, object))
            || (placements == 1 && admits_two_part_filaments(source, resolved, object)))
}

fn admits_spare_slot_annotation(
    source: &ProjectObject,
    placements: usize,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
    annotation: ProjectVolumeType,
) -> bool {
    if source.volumes().len() != 2 || resolved.logical_filament_count != 2 {
        return false;
    }
    let options = &object.object;
    if !options.enable_support.0 {
        // PrintObject.cpp:998–1001 skips generation without forced layers or a raft.
        return placements == 1;
    }
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    // Model.cpp:2713–2720 excludes the mask. Zero selectors use the object tool (Print.cpp:730–769).
    options.support_filament.0 == 0
        && options.support_interface_filament.0 == 0
        && !options.belt_purge_tower_object.0
        && !printer.enable_belt_purge_tower.0
        && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
        && printer.belt_slice_rotation == crate::BeltRotationAxis::X
        && source
            .volumes()
            .iter()
            .all(|volume| *volume.region_overrides() == RegionOptionOverrides::default())
        // PrintApply.cpp:1956–1959 gives each copy its own layer planes for the blocker.
        && (placements == 1
            || (placements == 2
                && annotation == ProjectVolumeType::SupportBlocker
                && lateral_placement_frame(source, printer.belt_slice_rotation, placements).is_some()))
}

fn admits_independent_parts(
    source: &ProjectObject,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
) -> bool {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    let region = &settings.process.region;
    // PrintObject.cpp:4378–4417 preserves explicit feature selectors over the part's extruder.
    let only_selector = |overrides: &RegionOptionOverrides| {
        *overrides
            == RegionOptionOverrides {
                extruder: overrides.extruder,
                ..Default::default()
            }
    };
    resolved.logical_filament_count == 2
        && settings.project.print.nozzle_diameter.0.len() == 2
        && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
        && printer.belt_slice_rotation == crate::BeltRotationAxis::X
        && !printer.enable_belt_purge_tower.0
        && !object.object.belt_purge_tower_object.0
        && source.volumes().len() == 2
        && model_parts(source).count() == 2
        && only_selector(source.region_overrides())
        && source
            .volumes()
            .iter()
            .all(|part| part.precise_seam().is_none() && only_selector(part.region_overrides()))
        && region.outer_wall_filament_id.0 == 0
        && region.inner_wall_filament_id.0 == 0
        && region.sparse_infill_filament_id.0 == 0
        && region.internal_solid_filament_id.0 == 0
        && region.top_surface_filament_id.0 == 0
        && region.bottom_surface_filament_id.0 == 0
}

fn admits_two_part_filaments(
    source: &ProjectObject,
    resolved: &BoundedResolvedProjectConfig,
    object: &ResolvedProjectObject,
) -> bool {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    let volumes = source.volumes();
    // SeamPlacer.cpp:2131–2141 slices precise helpers separately from the model parts.
    let has_seam_helper = volumes.len() == 3
        && volumes.iter().any(|volume| {
            volume.precise_seam().is_some()
                && !volume.mesh().triangles().is_empty()
                && *volume.region_overrides() == RegionOptionOverrides::default()
        });
    // Print.cpp:689–714 collects model and region selectors even when the
    // explicit feature assignments in PrintObject.cpp:4378–4417 use one tool.
    resolved.logical_filament_count == 2
        && resolved.usage.supported_used_filaments == [0, 1]
        && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
        && settings.project.print.nozzle_diameter.0.len() == 1
        && printer.belt_slice_rotation == crate::BeltRotationAxis::X
        && !printer.enable_belt_purge_tower.0
        && !object.object.belt_purge_tower_object.0
        && !object.object.enable_support.0
        && !super::brim::has_belt_brim(settings, &object.object)
        && (volumes.len() == 2 || has_seam_helper)
        && model_parts(source).count() == 2
        && !source.is_mm_painted(resolved.logical_filament_count)
        && volumes.iter().all(|volume| {
            let overrides = volume.region_overrides();
            *overrides
                == RegionOptionOverrides {
                    extruder: overrides.extruder,
                    ..Default::default()
                }
        })
}

fn admits_copy_overrides(volumes: &[ProjectVolume]) -> bool {
    let has_cutter = volumes
        .iter()
        .any(|volume| volume.volume_type() == ProjectVolumeType::NegativeVolume);
    volumes.iter().all(|volume| {
        let overrides = volume.region_overrides();
        if has_cutter {
            return volume.volume_type() != ProjectVolumeType::ParameterModifier
                && *overrides == RegionOptionOverrides::default();
        }
        // PrintObject.cpp:4395-4419 applies the part or modifier settings in each copy.
        *overrides
            == RegionOptionOverrides {
                wall_loops: overrides.wall_loops,
                ..Default::default()
            }
    })
}
