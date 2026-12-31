use std::collections::BTreeMap;

use super::geometry::{Object, Part};
use crate::project::facets_annotation::FacetsAnnotation;
use crate::{Project, ProjectVolume};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    offset: u32,
    fresh: bool,
    // Cross-object reuse: (owner object index, offset within that object).
    owner: Option<(usize, u32)>,
}

impl Slot {
    fn fresh(offset: u32) -> Self {
        Self {
            offset,
            fresh: true,
            owner: None,
        }
    }
}

struct Owner<'a> {
    facets: [&'a FacetsAnnotation; 4],
    object: usize,
    offset: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeshResources {
    objects: Vec<Vec<Slot>>,
}

impl MeshResources {
    /// The first owner of a mesh spans objects on both saved routes.
    /// Different facet annotations allocate a fresh resource without
    /// replacing that owner (bbs_3mf.cpp:7365-7401).
    pub(super) fn for_project(project: &Project, saved_route: bool) -> Option<Self> {
        let objects = project.objects();
        if objects.is_empty() || (!saved_route && project.plates().len() != 1) {
            return None;
        }
        if objects
            .iter()
            .any(|object| object.instances().is_empty() || object.volumes().is_empty())
        {
            return None;
        }
        Self::plan(objects.iter())
    }

    pub(super) fn for_plain<'a>(
        objects: impl ExactSizeIterator<Item = &'a crate::ProjectObject>,
    ) -> Option<Self> {
        Self::plan(objects)
    }

    /// The clones of one CLI input keep its mesh (`OrcaSlicer.cpp:1953-1967`).
    pub(super) fn for_clones(objects: &[Object]) -> Option<Self> {
        let mut owners: BTreeMap<usize, Owner<'_>> = BTreeMap::new();
        let mut plan = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            plan.push(model_plan_slots(object, index, &mut owners));
        }
        plan.iter()
            .flatten()
            .any(|slot| !slot.fresh)
            .then_some(Self { objects: plan })
    }

    pub(super) fn for_selection(project: &Project) -> Option<Self> {
        Self::plan(project.objects().iter())
    }

    fn plan<'a>(objects: impl ExactSizeIterator<Item = &'a crate::ProjectObject>) -> Option<Self> {
        let mut owners = BTreeMap::new();
        let mut plan = Vec::with_capacity(objects.len());
        for (index, object) in objects.enumerate() {
            let mut slots = Vec::with_capacity(object.volumes().len());
            let mut next_offset = 0;
            for volume in object.volumes() {
                let slot = slot_for(volume, index, next_offset, &mut owners);
                next_offset += u32::from(slot.fresh);
                slots.push(slot);
            }
            plan.push(slots);
        }
        let any_reuse = plan.iter().flatten().any(|slot| !slot.fresh);
        any_reuse.then_some(Self { objects: plan })
    }
}

fn slot_for<'a>(
    volume: &'a ProjectVolume,
    object_index: usize,
    offset: u32,
    owners: &mut BTreeMap<usize, Owner<'a>>,
) -> Slot {
    // bbs_3mf.cpp:7371-7399: identity is the shared mesh pointer, not the
    // loader metadata key; merge and assemble may renumber the key.
    let key = volume.mesh().geometry_identity();
    let facets = facets(volume);
    if let Some(owner) = owners.get(&key) {
        if owner.facets == facets {
            let shared = (owner.object != object_index).then_some((owner.object, owner.offset));
            return Slot {
                offset: owner.offset,
                fresh: false,
                owner: shared,
            };
        }
        // bbs_3mf.cpp:7379-7392: differing facets allocate a fresh resource
        // and the first owner keeps the pointer.
        return Slot::fresh(offset);
    }
    owners.insert(
        key,
        Owner {
            facets,
            object: object_index,
            offset,
        },
    );
    Slot::fresh(offset)
}

// bbs_3mf.cpp:7377-7382 compares every facet annotation. Texture slots
// have no Ares loader storage and the gate refuses texture paint on
// both routes, so admitted meshes carry empty texture facets here.

fn model_plan_slots<'a>(
    object: &'a Object,
    index: usize,
    owners: &mut BTreeMap<usize, Owner<'a>>,
) -> Vec<Slot> {
    let mut slots = Vec::with_capacity(object.parts.len());
    let mut next_offset = 0;
    for part in &object.parts {
        let Some(mesh) = part.mesh.loaded.as_ref() else {
            continue;
        };
        let slot = model_slot(
            index,
            next_offset,
            mesh.geometry_identity(),
            model_facets(part),
            owners,
        );
        next_offset += u32::from(slot.fresh);
        slots.push(slot);
    }
    slots
}

fn model_slot<'a>(
    object: usize,
    next_offset: u32,
    key: usize,
    facets: [&'a FacetsAnnotation; 4],
    owners: &mut BTreeMap<usize, Owner<'a>>,
) -> Slot {
    if let Some(owner) = owners.get(&key) {
        if owner.facets == facets {
            let shared = (owner.object != object).then_some((owner.object, owner.offset));
            return Slot {
                offset: owner.offset,
                fresh: false,
                owner: shared,
            };
        }
        return Slot::fresh(next_offset);
    }
    owners.insert(
        key,
        Owner {
            facets,
            object,
            offset: next_offset,
        },
    );
    Slot::fresh(next_offset)
}

fn model_facets(part: &Part) -> [&FacetsAnnotation; 4] {
    let mesh = &part.mesh;
    [
        &mesh.paint_supports,
        &mesh.paint_seam,
        &mesh.paint_color,
        &mesh.paint_fuzzy_skin,
    ]
}

fn facets(volume: &ProjectVolume) -> [&FacetsAnnotation; 4] {
    let mesh = volume.mesh();
    [
        &mesh.supported_facets,
        &mesh.seam_facets,
        &mesh.mmu_segmentation_facets,
        &mesh.fuzzy_skin_facets,
    ]
}

struct Resource {
    id: u32,
    path: String,
    defined: bool,
}

pub(super) struct ObjectEntry<'a> {
    pub(super) object: &'a Object,
    pub(super) id: u32,
    pub(super) backup_id: u32,
    pub(super) path: String,
    resources: Vec<Resource>,
}

impl ObjectEntry<'_> {
    pub(super) fn uuid_suffix(&self) -> &'static str {
        // bbs_3mf.cpp:7532-7534 distinguishes component objects with reuse.
        if self.resources.iter().any(|resource| !resource.defined) {
            "-71cb-4c03-9d28-80fed5dfa1dc"
        } else {
            "-61cb-4c03-9d28-80fed5dfa1dc"
        }
    }

    pub(super) fn parts(&self) -> impl Iterator<Item = (u32, &str, u32, &Part)> {
        self.resources
            .iter()
            .zip(&self.object.parts)
            .enumerate()
            .map(|(index, (resource, part))| {
                (
                    resource.id,
                    resource.path.as_str(),
                    (self.backup_id << 16) + index as u32,
                    part,
                )
            })
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = (u32, u32, &Part)> {
        self.resources
            .iter()
            .zip(&self.object.parts)
            .enumerate()
            .filter_map(|(index, (resource, part))| {
                resource.defined.then_some((
                    resource.id,
                    (self.backup_id << 16) + index as u32,
                    part,
                ))
            })
    }
}

pub(super) fn backup_object_entries(objects: &[Object]) -> Vec<ObjectEntry<'_>> {
    objects
        .iter()
        .map(|object| {
            let backup_id = object
                .backup_id
                .expect("the backup plan gives every object an id")
                as u32;
            let path = format!("3D/Objects/{}_{backup_id}.model", object.name);
            let resources = object
                .parts
                .iter()
                .enumerate()
                .map(|(part_index, _)| Resource {
                    id: (((part_index as u32) + 1) << 16) | backup_id,
                    path: path.clone(),
                    defined: true,
                })
                .collect();
            ObjectEntry {
                object,
                id: backup_id,
                backup_id,
                path,
                resources,
            }
        })
        .collect()
}

pub(super) fn object_entries<'a>(
    objects: &'a [Object],
    sharing: Option<&'a MeshResources>,
) -> Vec<ObjectEntry<'a>> {
    let sharing = sharing.filter(|plan| {
        plan.objects.len() == objects.len()
            && plan
                .objects
                .iter()
                .zip(objects)
                .all(|(slots, object)| slots.len() == object.parts.len())
    });
    let mut next_id = 1;
    let restored_id = |object: &Object| object.backup_id.map(i64::from);
    let backup_id_floor = objects
        .iter()
        .map(|object| object.backup_id_floor)
        .max()
        .unwrap_or(0);
    let mut next_backup_id = objects
        .iter()
        .filter_map(restored_id)
        .max()
        .unwrap_or(0)
        .max(backup_id_floor)
        .max(0)
        + 1;
    // bbs_3mf.cpp:7365-7400: reuse consumes no resource ID; the parent follows the meshes.
    let mut firsts: Vec<(u32, u32, String, u32)> = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        let first_mesh_id = next_id;
        let fresh = sharing.map_or(object.parts.len() as u32, |plan| {
            plan.objects[index].iter().filter(|slot| slot.fresh).count() as u32
        });
        let id = first_mesh_id + fresh;
        next_id = id + 1;
        let backup_id = restored_id(object).unwrap_or_else(|| {
            let id = next_backup_id;
            next_backup_id += 1;
            id
        });
        firsts.push((
            id,
            backup_id as u32,
            format!("3D/Objects/{}_{backup_id}.model", object.name),
            first_mesh_id,
        ));
    }
    objects
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let (id, backup_id, path, first_mesh_id) = &firsts[index];
            let resources = object
                .parts
                .iter()
                .enumerate()
                .map(|(part_index, _)| {
                    match sharing.and_then(|plan| plan.objects[index].get(part_index)) {
                        Some(slot) if slot.fresh => Resource {
                            id: first_mesh_id + slot.offset,
                            path: path.clone(),
                            defined: true,
                        },
                        Some(slot) => {
                            let (owner, offset) = slot.owner.unwrap_or((index, slot.offset));
                            Resource {
                                id: firsts[owner].3 + offset,
                                path: firsts[owner].2.clone(),
                                defined: false,
                            }
                        }
                        None => Resource {
                            id: first_mesh_id + part_index as u32,
                            path: path.clone(),
                            defined: true,
                        },
                    }
                })
                .collect();
            ObjectEntry {
                object,
                id: *id,
                backup_id: *backup_id,
                path: path.clone(),
                resources,
            }
        })
        .collect()
}
