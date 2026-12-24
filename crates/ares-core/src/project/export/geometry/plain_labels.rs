use super::super::{MeshResources, SavedPlate};
use super::Object;
use super::load::PlainEmbedded;

pub(crate) struct PlainLoad {
    pub objects: Vec<Object>,
    pub embedded: Option<PlainEmbedded>,
    pub(in crate::project::export) mesh_resources: Option<MeshResources>,
    pub(in crate::project::export) plates: Vec<SavedPlate>,
    pub(crate) orientation_reports: Vec<crate::OrientationReport>,
}

// PartPlate.cpp:8374-8385,8450-8455 stores the rebuilt plate membership.
// Virtual-bed items stay in the model but have no physical plate entry.
pub(super) fn arranged_plates(
    project: &crate::Project,
    indices: &std::collections::HashMap<u32, usize>,
) -> Vec<SavedPlate> {
    project
        .plates()
        .iter()
        .map(|plate| {
            let mut instances: Vec<_> = plate
                .instances()
                .iter()
                .map(|&[object, instance, label]| (indices[&object], instance, label))
                .collect();
            instances.sort_unstable();
            SavedPlate::plain(instances)
        })
        .collect()
}

/// Fresh volumes by object and volume index in upstream generation order
/// (`bbs_3mf.cpp:2140-2185` split copies first, then originals at
/// `:2257-2317`): the first volume per sharing key is fresh
/// (`center_geometry_after_creation`, `Model.cpp:2793-2808`); later
/// volumes reuse the shared mesh (`:5346-5374`) and keep zero offset.
pub(super) fn fresh_volumes(
    objects: &[crate::ProjectObject],
    copy_count: usize,
) -> std::collections::BTreeSet<(u32, usize)> {
    let (originals, copies) = objects.split_at(objects.len() - copy_count);
    let mut roots: Vec<_> = originals.iter().collect();
    roots.sort_by_key(|object| object.id());
    let mut seen = std::collections::HashSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    for object in copies.iter().chain(roots) {
        for (index, volume) in object.volumes().iter().enumerate() {
            if seen.insert(volume.mesh_sharing_key()) {
                fresh.insert((object.id(), index));
            }
        }
    }
    fresh
}
