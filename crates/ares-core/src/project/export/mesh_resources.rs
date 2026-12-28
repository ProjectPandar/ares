use std::collections::BTreeMap;

use super::{
    MODEL,
    geometry::{Object, Part},
};
use crate::project::facets_annotation::FacetsAnnotation;
use crate::{Project, ProjectVolume, ProjectVolumeType};

#[derive(Clone, Copy)]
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
    geometry: usize,
    facets: [&'a FacetsAnnotation; 4],
    object: usize,
    offset: u32,
}

pub(super) struct MeshResources {
    objects: Vec<Vec<Slot>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Plain,
    Saved,
    Sliced,
    Selection,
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
        let route = if saved_route {
            Route::Saved
        } else {
            Route::Sliced
        };
        Self::plan(objects.iter(), route)
    }

    pub(super) fn for_plain<'a>(
        objects: impl ExactSizeIterator<Item = &'a crate::ProjectObject>,
    ) -> Option<Self> {
        Self::plan(objects, Route::Plain)
    }

    /// The clones of one CLI input keep its mesh (`OrcaSlicer.cpp:1953-1967`).
    pub(super) fn for_clones(objects: &[Object]) -> Option<Self> {
        let mut owners = BTreeMap::new();
        let plan: Vec<Vec<Slot>> = objects
            .iter()
            .enumerate()
            .map(|(index, object)| {
                let owned = object
                    .parts
                    .iter()
                    .filter_map(|part| part.mesh.loaded.as_ref());
                owned
                    .map(|mesh| {
                        let owner = *owners.entry(mesh.geometry_identity()).or_insert(index);
                        Slot {
                            offset: 0,
                            fresh: owner == index,
                            owner: (owner != index).then_some((owner, 0)),
                        }
                    })
                    .collect()
            })
            .collect();
        plan.iter()
            .flatten()
            .any(|slot| !slot.fresh)
            .then_some(Self { objects: plan })
    }

    pub(super) fn for_selection(project: &Project) -> Option<Self> {
        Self::plan(project.objects().iter(), Route::Selection)
    }

    fn plan<'a>(
        objects: impl ExactSizeIterator<Item = &'a crate::ProjectObject>,
        route: Route,
    ) -> Option<Self> {
        let mut owners = BTreeMap::new();
        let mut plan = Vec::with_capacity(objects.len());
        for (index, object) in objects.enumerate() {
            let mut slots = Vec::with_capacity(object.volumes().len());
            let mut next_offset = 0;
            for volume in object.volumes() {
                let non_ordinary = volume.volume_type() != ProjectVolumeType::ModelPart;
                let keep_fresh =
                    route == Route::Selection || (route == Route::Saved && non_ordinary);
                let slot = match slot_for(volume, index, next_offset, &mut owners, route) {
                    Some(slot) => slot,
                    None if keep_fresh => Slot::fresh(next_offset),
                    None => return None,
                };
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
    owners: &mut BTreeMap<u32, Owner<'a>>,
    route: Route,
) -> Option<Slot> {
    if !is_shareable_part(volume, route) {
        return None;
    }
    let key = volume.mesh_sharing_key();
    let facets = facets(volume);
    let geometry = volume.mesh().geometry_identity();
    if let Some(owner) = owners.get(&key) {
        if owner.geometry != geometry {
            return None;
        }
        if owner.facets == facets {
            let shared = (owner.object != object_index).then_some((owner.object, owner.offset));
            return Some(Slot {
                offset: owner.offset,
                fresh: false,
                owner: shared,
            });
        }
        // bbs_3mf.cpp:7379-7392: differing facets allocate a fresh resource
        // and the first owner keeps the key.
        return Some(Slot::fresh(offset));
    }
    owners.insert(
        key,
        Owner {
            geometry,
            facets,
            object: object_index,
            offset,
        },
    );
    Some(Slot::fresh(offset))
}

// bbs_3mf.cpp:7377-7382 compares every facet annotation. Texture slots
// have no Ares loader storage and the gate refuses texture paint on
// both routes, so admitted meshes carry empty texture facets here.
fn facets(volume: &ProjectVolume) -> [&FacetsAnnotation; 4] {
    let mesh = volume.mesh();
    [
        &mesh.supported_facets,
        &mesh.seam_facets,
        &mesh.mmu_segmentation_facets,
        &mesh.fuzzy_skin_facets,
    ]
}

fn is_shareable_part(volume: &ProjectVolume, route: Route) -> bool {
    // Plain components reference meshes in the start part itself.
    (route == Route::Plain || volume.source_model_path() != MODEL)
        && volume.volume_type() == ProjectVolumeType::ModelPart
        && (route != Route::Selection
            || facets(volume)
                .into_iter()
                .all(|annotation| annotation.mapping.is_empty()))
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
    let mut next_backup_id = objects
        .iter()
        .filter_map(restored_id)
        .max()
        .unwrap_or(0)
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
