use crate::{ProjectObject, ProjectVolumeType};

pub(super) fn admits_volumes(source: &ProjectObject, placements: usize, slots: usize) -> bool {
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
    super::model_parts(source).next().is_some()
        && !volumes.iter().any(|volume| match volume.volume_type() {
            ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier => false,
            ProjectVolumeType::NegativeVolume => {
                volumes.len() != 2 && !has_two_cutters_or_modifiers
            }
            ProjectVolumeType::SupportEnforcer | ProjectVolumeType::SupportBlocker => true,
        })
        && (volumes.len() <= 1 || (placements == 1 && slots == 1))
}
