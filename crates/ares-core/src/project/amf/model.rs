use std::collections::BTreeMap;

use super::instance::Instance;
use crate::{ProjectInstance, ProjectObject, ProjectVolume, Transform3d};

pub(super) struct Volume {
    pub(super) name: String,
    pub(super) facets: Vec<[i32; 3]>,
}

pub(super) struct Object {
    pub(super) name: String,
    pub(super) volumes: Vec<ProjectVolume>,
}

pub(super) struct InstanceEntry {
    pub(super) idx: i32,
    pub(super) instances: Vec<Instance>,
}

impl Default for InstanceEntry {
    fn default() -> Self {
        Self {
            idx: -1,
            instances: Vec::new(),
        }
    }
}

pub(super) struct Document {
    pub(super) objects: Vec<Object>,
    pub(super) instances: BTreeMap<String, InstanceEntry>,
    pub(super) use_inches: bool,
}

impl Document {
    /// `AMFParserContext::endDocument` and `Model::add_default_instances`.
    pub(super) fn into_objects(self, filename: &str) -> (Vec<ProjectObject>, bool) {
        let mut objects: Vec<ProjectObject> = self
            .objects
            .into_iter()
            .enumerate()
            .map(|(index, object)| {
                ProjectObject::new(
                    filename.to_owned(),
                    index as u32 + 1,
                    (
                        object.name,
                        String::new(),
                        Default::default(),
                        Default::default(),
                    ),
                    object.volumes,
                    Vec::new(),
                )
            })
            .collect();
        for (_, entry) in self.instances {
            apply_entry(&mut objects, entry);
        }
        for object in &mut objects {
            if object.instances().is_empty() {
                let id = object.id();
                object.add_instance(ProjectInstance::new(
                    [id, 0, id],
                    true,
                    true,
                    Transform3d::IDENTITY,
                ));
            }
        }
        (objects, self.use_inches)
    }
}

fn apply_entry(objects: &mut Vec<ProjectObject>, entry: InstanceEntry) {
    if entry.idx < 0 {
        return;
    }
    let source = entry.idx as usize;
    if source >= objects.len() {
        return;
    }
    let mut target = source;
    for (position, instance) in entry.instances.into_iter().enumerate() {
        if position > 0 {
            let clone = objects[source].clone_without_instances();
            objects.push(clone);
            target = objects.len() - 1;
        }
        if instance.anything_set() {
            let id = objects[target].id();
            objects[target].add_instance(ProjectInstance::new(
                [id, 0, id],
                instance.printable,
                true,
                instance.transform(),
            ));
        }
    }
}

/// `its_compactify_vertices` (`TriangleMesh.cpp:773`): keep referenced
/// vertices in order of first use.
pub(super) fn compactify(vertices: &mut Vec<[f32; 3]>, triangles: &mut [[u32; 3]]) {
    let mut map = vec![usize::MAX; vertices.len()];
    for face in triangles.iter() {
        for &index in face {
            map[index as usize] = 0;
        }
    }
    let mut next = 0;
    for index in 0..vertices.len() {
        if map[index] != usize::MAX {
            map[index] = next;
            vertices[next] = vertices[index];
            next += 1;
        }
    }
    vertices.truncate(next);
    for face in triangles.iter_mut() {
        for index in face {
            *index = map[*index as usize] as u32;
        }
    }
}
