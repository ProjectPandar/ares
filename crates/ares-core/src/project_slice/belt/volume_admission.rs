use super::{model_parts, support_admission::admits_support};
use crate::{ObjectOptions, ProjectObject, ProjectSettings, ProjectVolumeType};

pub(super) fn admits_volumes(
    source: &ProjectObject,
    placements: usize,
    slots: usize,
    settings: &ProjectSettings,
    options: &ObjectOptions,
) -> bool {
    let volumes = source.volumes();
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
                volumes.len() != 2 || !admits_support(settings, options, source, Some(annotation))
            }
        })
        && (volumes.len() <= 1 || slots == 1)
}
