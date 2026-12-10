use std::collections::BTreeMap;

use super::{
    MODEL,
    geometry::{Object, Part},
};
use crate::{Project, ProjectVolume, ProjectVolumeType};

pub(super) struct MeshResources {
    objects: Vec<MeshObject>,
}

struct MeshObject {
    id: u32,
    slots: Vec<MeshSlot>,
}

#[derive(Clone, Copy)]
struct MeshSlot {
    id: u32,
    owner: usize,
    reuse: bool,
}

impl MeshResources {
    pub(super) fn for_project(project: &Project) -> Option<Self> {
        let ([_], [_]) = (project.plates(), project.objects()) else {
            return None;
        };
        Self::for_selection(project)
    }

    pub(super) fn for_selection(project: &Project) -> Option<Self> {
        let mut owners = BTreeMap::new();
        let mut next_id = 1;
        let mut reused = false;
        let objects = project
            .objects()
            .iter()
            .enumerate()
            .map(|(owner, object)| {
                let slots = object
                    .volumes()
                    .iter()
                    .map(|volume| {
                        let slot = mesh_slot(&mut next_id, owner, &mut owners, volume);
                        reused |= slot.reuse;
                        slot
                    })
                    .collect();
                let id = next_id;
                next_id += 1;
                MeshObject { id, slots }
            })
            .collect();
        reused.then_some(Self { objects })
    }
}

fn mesh_slot(
    next_id: &mut u32,
    owner: usize,
    owners: &mut BTreeMap<(u32, usize), MeshSlot>,
    volume: &ProjectVolume,
) -> MeshSlot {
    let key = is_unpainted_split_part(volume)
        .then(|| (volume.mesh_sharing_key(), volume.mesh().geometry_identity()));
    if let Some(slot) = key.as_ref().and_then(|key| owners.get(key)) {
        return MeshSlot {
            reuse: true,
            ..*slot
        };
    }
    let slot = MeshSlot {
        id: *next_id,
        owner,
        reuse: false,
    };
    *next_id += 1;
    if let Some(key) = key {
        owners.insert(key, slot);
    }
    slot
}

fn is_unpainted_split_part(volume: &ProjectVolume) -> bool {
    let mesh = volume.mesh();
    volume.source_model_path() != MODEL
        && volume.volume_type() == ProjectVolumeType::ModelPart
        && [
            &mesh.supported_facets,
            &mesh.seam_facets,
            &mesh.mmu_segmentation_facets,
            &mesh.fuzzy_skin_facets,
        ]
        .into_iter()
        .all(|facets| facets.mapping.is_empty())
}

pub(super) struct ObjectEntry<'a> {
    pub(super) object: &'a Object,
    pub(super) id: u32,
    pub(super) backup_id: u32,
    pub(super) path: String,
    index: usize,
    first_mesh_id: u32,
    sharing: Option<&'a MeshObject>,
}

impl ObjectEntry<'_> {
    pub(super) fn uuid_suffix(&self) -> &'static str {
        // bbs_3mf.cpp:7532–7534 distinguishes component objects with reuse.
        if self
            .sharing
            .is_some_and(|plan| plan.slots.iter().any(|slot| slot.reuse))
        {
            "-71cb-4c03-9d28-80fed5dfa1dc"
        } else {
            "-61cb-4c03-9d28-80fed5dfa1dc"
        }
    }

    pub(super) fn mesh_owner(&self, volume_index: usize) -> usize {
        self.sharing
            .map_or(self.index, |plan| plan.slots[volume_index].owner)
    }

    fn slots(&self) -> impl Iterator<Item = (u32, u32, &Part, bool)> {
        self.object.parts.iter().enumerate().map(|(index, part)| {
            let (id, reuse) =
                self.sharing
                    .map_or((self.first_mesh_id + index as u32, false), |plan| {
                        let slot = plan.slots[index];
                        (slot.id, slot.reuse)
                    });
            (id, (self.backup_id << 16) + index as u32, part, reuse)
        })
    }

    pub(super) fn parts(&self) -> impl Iterator<Item = (u32, u32, &Part)> {
        self.slots().map(|(id, uuid, part, _)| (id, uuid, part))
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = (u32, u32, &Part)> {
        self.slots()
            .filter_map(|(id, uuid, part, reuse)| (!reuse).then_some((id, uuid, part)))
    }
}

pub(super) fn object_entries<'a>(
    objects: &'a [Object],
    sharing: Option<&'a MeshResources>,
) -> Vec<ObjectEntry<'a>> {
    let mut next_id = 1;
    let restored_id = |object: &Object| object.backup_id.map(i64::from);
    let mut next_backup_id = objects
        .iter()
        .filter_map(restored_id)
        .max()
        .unwrap_or(0)
        .max(0)
        + 1;
    objects
        .iter()
        .enumerate()
        .map(|(index, object)| {
            // bbs_3mf.cpp:7365–7400: reuse consumes no resource ID; the parent follows the meshes.
            let sharing = sharing.map(|plan| &plan.objects[index]);
            let first_mesh_id = next_id;
            let id =
                sharing.map_or_else(|| first_mesh_id + object.parts.len() as u32, |plan| plan.id);
            next_id = id + 1;
            let backup_id = restored_id(object).unwrap_or_else(|| {
                let id = next_backup_id;
                next_backup_id += 1;
                id
            });
            ObjectEntry {
                object,
                id,
                backup_id: backup_id as u32,
                path: format!("3D/Objects/{}_{backup_id}.model", object.name),
                index,
                first_mesh_id,
                sharing,
            }
        })
        .collect()
}
