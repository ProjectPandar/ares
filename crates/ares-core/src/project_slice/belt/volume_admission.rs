use super::{
    model_parts,
    support_admission::{admits_lateral_enforcer_pair, admits_support},
};
use crate::{
    ProcessPrintSequence, ProjectObject, ProjectVolumeType, RegionOptionOverrides,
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
    // PrintObjectSlice.cpp:482-513 subtracts negative volumes over the
    // volume regions independently of the configured slot inventory, so
    // model parts beside cutters share the unused-slot shape.
    let admits_unused_slot = volumes.len() >= 2
        && volumes.iter().all(|volume| {
            matches!(
                volume.volume_type(),
                ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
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
                && volumes
                    .iter()
                    .all(|volume| *volume.region_overrides() == RegionOptionOverrides::default())));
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
        && (volumes.len() <= 1 || slots == 1 || admits_unused_slot)
}
