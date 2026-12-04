use super::{
    model_parts,
    support_admission::{admits_lateral_enforcer_pair, admits_support},
};
use crate::{
    ObjectOptions, ProjectObject, ProjectVolumeType,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(super) fn admits_volumes(
    source: &ProjectObject,
    placements: usize,
    resolved: &BoundedResolvedProjectConfig,
    options: &ObjectOptions,
) -> bool {
    let volumes = source.volumes();
    let slots = resolved.logical_filament_count;
    let settings = &resolved.views.full;
    let admits_unused_slot = placements == 1
        && volumes.len() >= 2
        && model_parts(source).count() == volumes.len()
        && settings.project.print.nozzle_diameter.0.len() == 1
        && matches!(
            (slots, resolved.usage.supported_used_filaments.as_slice()),
            (2.., [slot]) if *slot < slots
        );
    let admits_enforcer_pair = options.enable_support.0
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
                (volumes.len() != 2 && !admits_enforcer_pair)
                    || !admits_support(settings, options, source, Some(annotation))
            }
        })
        && (volumes.len() <= 1 || slots == 1 || admits_unused_slot)
}
