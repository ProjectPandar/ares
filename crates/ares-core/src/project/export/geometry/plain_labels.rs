use super::super::{MeshResources, SavedPlate};
use super::Object;
use super::load::PlainEmbedded;

pub(crate) struct PlainLoad {
    pub objects: Vec<Object>,
    pub embedded: Option<PlainEmbedded>,
    /// Settings composed from preset files, for an input without its own.
    pub settings: Option<Vec<u8>>,
    pub diagnostics: Vec<crate::SavedProjectDiagnostic>,
    pub(in crate::project::export) mesh_resources: Option<MeshResources>,
    pub(in crate::project::export) plates: Vec<SavedPlate>,
    pub(in crate::project::export) project_presets: Vec<crate::project::ProjectPreset>,
    pub(in crate::project::export) writer_members: PlainWriterMembers,
}

/// The stored archive members the writer regenerates from loaded model state
/// (`bbs_3mf.cpp:6687-6712,6749,6839,7883-7944,9079-9132`). Kept in one value
/// so every plain writer route carries the same set.
#[derive(Default)]
pub(in crate::project::export) struct PlainWriterMembers {
    pub(in crate::project::export) stored_members: Vec<(String, Vec<u8>)>,
    pub(in crate::project::export) cut_information: Option<(String, Vec<u8>)>,
    pub(in crate::project::export) custom_gcodes: Option<(String, Vec<u8>)>,
    pub(in crate::project::export) texture_members: Vec<(String, Vec<u8>)>,
}

impl PlainWriterMembers {
    pub(in crate::project::export) fn from_project(
        project: &crate::Project,
    ) -> Result<Self, crate::SliceError> {
        let raw = &project.documents().project_settings_raw;
        Ok(Self {
            stored_members: crate::project::layer_height_profiles::stored_members(
                project.objects(),
            )?,
            cut_information: crate::project::cut_information::write(project.objects())?,
            custom_gcodes: crate::project::plate_custom_gcodes::save::write(
                project.plates_custom_gcodes(),
                &crate::project::plate_custom_gcodes::save::TickGCodes {
                    pause: super::super::scene::text(raw, "machine_pause_gcode"),
                    template: super::super::scene::text(raw, "template_custom_gcode"),
                },
            ),
            texture_members: super::texture_members(project),
        })
    }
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
) -> std::collections::BTreeSet<(u32, usize)> {
    let (copies, mut roots): (Vec<_>, Vec<_>) =
        objects.iter().partition(|object| object.is_split_copy());
    roots.sort_by_key(|object| object.id());
    let mut seen = std::collections::HashSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    for object in copies.into_iter().chain(roots) {
        for (index, volume) in object.volumes().iter().enumerate() {
            if seen.insert(volume.mesh_sharing_key()) {
                fresh.insert((object.id(), index));
            }
        }
    }
    fresh
}

pub(super) fn fresh_volumes_many(
    objects: &[crate::ProjectObject],
    inputs: &[usize],
) -> std::collections::BTreeSet<(u32, usize)> {
    let mut seen = std::collections::HashSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    let mut start = 0;
    for &len in inputs {
        let span = &objects[start..start + len];
        let (copies, roots): (Vec<_>, Vec<_>) =
            span.iter().partition(|object| object.is_split_copy());
        for object in copies.into_iter().chain(roots) {
            mark_fresh_object(object, &mut seen, &mut fresh);
        }
        start += len;
    }
    fresh
}

fn mark_fresh_object(
    object: &crate::ProjectObject,
    seen: &mut std::collections::HashSet<u32>,
    fresh: &mut std::collections::BTreeSet<(u32, usize)>,
) {
    for (index, volume) in object.volumes().iter().enumerate() {
        if seen.insert(volume.mesh_sharing_key()) {
            fresh.insert((object.id(), index));
        }
    }
}
