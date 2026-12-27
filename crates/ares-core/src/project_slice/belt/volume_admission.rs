use crate::{
    ProjectObject, ProjectVolumeType, RegionOptionOverrides,
    project::effective_config::types::ResolvedProjectObject,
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
