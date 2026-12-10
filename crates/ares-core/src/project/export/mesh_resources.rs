use std::collections::{BTreeMap, BTreeSet};

use super::{
    MODEL,
    geometry::{Object, Part},
};
use crate::{Project, ProjectVolume, ProjectVolumeType};

#[derive(Clone, Copy)]
struct Slot {
    offset: u32,
    reuse: bool,
}

pub(super) struct MeshResources {
    slots: Vec<Slot>,
    count: u32,
}

impl MeshResources {
    pub(super) fn for_project(project: &Project) -> Option<Self> {
        let ([_], [object]) = (project.plates(), project.objects()) else {
            return None;
        };
        let volumes = object.volumes();
        if object.instances().is_empty()
            || object
                .instances()
                .iter()
                .any(|instance| !instance.printable())
            || volumes.len() < 2
        {
            return None;
        }
        let mut ids = BTreeSet::new();
        let mut owners = BTreeMap::new();
        let mut slots = Vec::with_capacity(volumes.len());
        for volume in volumes {
            if !is_unpainted_split_part(volume) || !ids.insert(volume.id()) {
                return None;
            }
            let key = volume.mesh_sharing_key();
            let reuse = key != volume.id();
            let geometry = volume.mesh().geometry_identity();
            let offset = if reuse {
                owners.get(&key).filter(|(owner, _)| *owner == geometry)?.1
            } else {
                let offset = owners.len() as u32;
                owners.insert(key, (geometry, offset));
                offset
            };
            slots.push(Slot { offset, reuse });
        }
        (owners.len() < slots.len()).then_some(Self {
            slots,
            count: owners.len() as u32,
        })
    }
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
    first_mesh_id: u32,
    sharing: Option<&'a MeshResources>,
}

impl ObjectEntry<'_> {
    pub(super) fn uuid_suffix(&self) -> &'static str {
        // bbs_3mf.cpp:7532–7534 distinguishes component objects with reuse.
        if self.sharing.is_some() {
            "-71cb-4c03-9d28-80fed5dfa1dc"
        } else {
            "-61cb-4c03-9d28-80fed5dfa1dc"
        }
    }

    fn slots(&self) -> impl Iterator<Item = (u32, u32, &Part, bool)> {
        self.object.parts.iter().enumerate().map(|(index, part)| {
            let slot = self.sharing.map_or(
                Slot {
                    offset: index as u32,
                    reuse: false,
                },
                |plan| plan.slots[index],
            );
            (
                self.first_mesh_id + slot.offset,
                (self.backup_id << 16) + index as u32,
                part,
                slot.reuse,
            )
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
    let sharing = sharing
        .filter(|plan| matches!(objects, [object] if object.parts.len() == plan.slots.len()));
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
        .map(|object| {
            // bbs_3mf.cpp:7365–7400: reuse consumes no resource ID; the parent follows the meshes.
            let first_mesh_id = next_id;
            let id = next_id + sharing.map_or(object.parts.len() as u32, |plan| plan.count);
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
                first_mesh_id,
                sharing,
            }
        })
        .collect()
}
