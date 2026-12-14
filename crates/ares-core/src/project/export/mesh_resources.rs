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

struct Owner<'a> {
    geometry: usize,
    facets: [&'a FacetsAnnotation; 4],
    object: usize,
    offset: u32,
}

pub(super) struct MeshResources {
    objects: Vec<Vec<Slot>>,
}

impl MeshResources {
    /// The project-wide sharing plan of bbs_3mf.cpp:7365-7400: a volume whose
    /// imported sharing key was already seen with the same geometry and equal
    /// facet annotations reuses the owner's resource; otherwise it allocates
    /// a fresh one and becomes the key's owner (:7392). The sliced route
    /// admits one object of at least two split parts over any number of
    /// printable instances; the saved route admits any number of ordinary
    /// parts per object over any number of objects on any number of plates;
    /// the map has no plate barrier (`bbs_3mf.cpp:7371-7392`). Painted
    /// ordinary volumes participate on both routes: reuse still requires
    /// equal facet annotations (`:7377-7382`); the gate refuses kinds that
    /// are not admitted on the route before the writer runs.
    pub(super) fn for_project(project: &Project, saved_route: bool) -> Option<Self> {
        let objects = project.objects();
        if objects.is_empty() || (!saved_route && project.plates().len() != 1) {
            return None;
        }
        if !saved_route && objects.len() != 1 {
            return None;
        }
        if saved_route
            && objects
                .iter()
                .any(|object| object.instances().is_empty() || object.volumes().is_empty())
        {
            return None;
        }
        let mut owners: BTreeMap<u32, Owner<'_>> = BTreeMap::new();
        let mut plan = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            if !saved_route && !sliced_admits(object) {
                return None;
            }
            let mut slots = Vec::with_capacity(object.volumes().len());
            for volume in object.volumes() {
                // bbs_3mf.cpp:7372,7392,7396: a non-ordinary volume carries
                // its own mesh, so upstream allocates it a fresh resource;
                // on the saved route that keeps the plan for the remaining
                // volumes, while the sliced route keeps aborting to no plan.
                let non_ordinary = volume.volume_type() != ProjectVolumeType::ModelPart;
                let slot = match slot_for(volume, index, &slots, &mut owners, true) {
                    Some(slot) => slot,
                    None if saved_route && non_ordinary => Slot {
                        offset: slots.iter().filter(|slot| slot.fresh).count() as u32,
                        fresh: true,
                        owner: None,
                    },
                    None => return None,
                };
                slots.push(slot);
            }
            plan.push(slots);
        }
        let any_reuse = plan.iter().flatten().any(|slot| !slot.fresh);
        any_reuse.then_some(Self { objects: plan })
    }
}

impl MeshResources {
    /// Plain-route sharing plan for expanded single-part objects
    /// (`bbs_3mf.cpp:7371-7396`): the first object carrying a sharing
    /// key defines its mesh resource; later objects with the same key
    /// reuse the defining object's resource.
    pub(super) fn for_plain(objects: &[Object], keys: &[u32]) -> Option<Self> {
        if objects.is_empty()
            || objects.len() != keys.len()
            || objects.iter().any(|object| object.parts.len() != 1)
        {
            return None;
        }
        let mut owners: BTreeMap<u32, usize> = BTreeMap::new();
        let mut plan = Vec::with_capacity(objects.len());
        for (index, key) in keys.iter().enumerate() {
            match owners.get(key) {
                Some(&owner) => plan.push(vec![Slot {
                    offset: 0,
                    fresh: false,
                    owner: Some((owner, 0)),
                }]),
                None => {
                    owners.insert(*key, index);
                    plan.push(vec![Slot {
                        offset: 0,
                        fresh: true,
                        owner: None,
                    }]);
                }
            }
        }
        let any_reuse = plan.iter().flatten().any(|slot| !slot.fresh);
        any_reuse.then_some(Self { objects: plan })
    }
}

impl MeshResources {
    /// Selection-scope plan (multi-plate sliced selection): every object is
    /// planned, non-split volumes keep a fresh slot, and the plan exists
    /// only when some volume reuses another's resource.
    pub(super) fn for_selection(project: &Project) -> Option<Self> {
        let mut owners: BTreeMap<u32, Owner<'_>> = BTreeMap::new();
        let mut plan = Vec::with_capacity(project.objects().len());
        for (index, object) in project.objects().iter().enumerate() {
            let mut slots = Vec::with_capacity(object.volumes().len());
            for volume in object.volumes() {
                let slot =
                    slot_for(volume, index, &slots, &mut owners, false).unwrap_or_else(|| Slot {
                        offset: slots.iter().filter(|slot| slot.fresh).count() as u32,
                        fresh: true,
                        owner: None,
                    });
                slots.push(slot);
            }
            plan.push(slots);
        }
        let any_reuse = plan.iter().flatten().any(|slot| !slot.fresh);
        any_reuse.then_some(Self { objects: plan })
    }
}

fn sliced_admits(object: &crate::ProjectObject) -> bool {
    let instances = object.instances();
    !instances.is_empty()
        && instances.iter().all(|instance| instance.printable())
        && object.volumes().len() >= 2
}

fn slot_for<'a>(
    volume: &'a ProjectVolume,
    object_index: usize,
    slots: &[Slot],
    owners: &mut BTreeMap<u32, Owner<'a>>,
    admit_painted: bool,
) -> Option<Slot> {
    if !is_shareable_part(volume, admit_painted) {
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
        let offset = slots.iter().filter(|slot| slot.fresh).count() as u32;
        return Some(Slot {
            offset,
            fresh: true,
            owner: None,
        });
    }
    let offset = slots.iter().filter(|slot| slot.fresh).count() as u32;
    owners.insert(
        key,
        Owner {
            geometry,
            facets,
            object: object_index,
            offset,
        },
    );
    Some(Slot {
        offset,
        fresh: true,
        owner: None,
    })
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

fn is_shareable_part(volume: &ProjectVolume, admit_painted: bool) -> bool {
    volume.source_model_path() != MODEL
        && volume.volume_type() == ProjectVolumeType::ModelPart
        && (admit_painted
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
