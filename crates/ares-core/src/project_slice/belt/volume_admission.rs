use super::{model_parts, support_admission::admits_support};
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
    let admits_unused_slot = volumes.len() >= 2
        && model_parts(source).count() == volumes.len()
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
                placements == 1 && volumes.len() != 2 && !has_two_cutters_or_modifiers
            }
            annotation @ (ProjectVolumeType::SupportEnforcer
            | ProjectVolumeType::SupportBlocker) => {
                volumes.len() != 2
                    || !admits_support(settings, &object.object, source, Some(annotation))
            }
        })
        && (volumes.len() <= 1 || slots == 1 || admits_unused_slot)
}
