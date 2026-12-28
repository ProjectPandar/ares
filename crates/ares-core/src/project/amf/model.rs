use std::collections::BTreeMap;

use super::{AmfRead, instance::Instance};
use crate::{
    ProjectInstance, ProjectObject, ProjectVolume, Transform3d,
    project::domain::object_id::ObjectIdCounter,
};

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
    pub(super) materials: usize,
    pub(super) instances: BTreeMap<String, InstanceEntry>,
    pub(super) use_inches: bool,
}

impl Document {
    /// `AMFParserContext::endDocument` (`Format/AMF.cpp:861-889`) and
    /// `Model::add_default_instances` (`Model.cpp:805-812`), mirroring the
    /// exact `ObjectBase::s_last_id` progression.
    pub(super) fn into_objects(self, filename: &str) -> AmfRead {
        let mut ids = ObjectIdCounter::model_read();
        ids.add_materials(self.materials);
        let mut objects: Vec<ProjectObject> = self
            .objects
            .into_iter()
            .enumerate()
            .map(|(index, object)| {
                ids.add_object_volumes(object.volumes.len());
                let mut object = ProjectObject::new(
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
                );
                object.input_file = filename.to_owned();
                object
            })
            .collect();
        let mut clone_extra_ids = 0u32;
        for (_, entry) in self.instances {
            clone_extra_ids += apply_entry(&mut objects, entry, &mut ids);
        }
        for object in &mut objects {
            if object.instances().is_empty() {
                let id = object.id();
                let label = ids.add_instance();
                object.add_instance(ProjectInstance::unassigned(
                    [id, 0, label],
                    true,
                    true,
                    Transform3d::IDENTITY,
                    None,
                ));
            }
        }
        AmfRead {
            objects,
            use_inches: self.use_inches,
            import_extra_ids: self.materials as u32 * 2 + clone_extra_ids,
        }
    }
}

fn apply_entry(
    objects: &mut Vec<ProjectObject>,
    entry: InstanceEntry,
    ids: &mut ObjectIdCounter,
) -> u32 {
    if entry.idx < 0 {
        return 0;
    }
    let source = entry.idx as usize;
    if source >= objects.len() {
        return 0;
    }
    let mut target = source;
    let mut extra_ids = 0u32;
    for (position, instance) in entry.instances.into_iter().enumerate() {
        if position > 0 {
            let source_instances = objects[source].instances().len();
            ids.copy_object(objects[source].volumes().len(), source_instances);
            // `cli_merge` already counts the pushed clone's object/volume IDs; only the
            // immediately-cleared copied instances and layer-height profile remain uncounted.
            extra_ids += source_instances as u32 + 1;
            let clone = objects[source].clone_without_instances();
            objects.push(clone);
            target = objects.len() - 1;
        }
        if instance.anything_set() {
            let id = objects[target].id();
            let label = ids.add_instance();
            objects[target].add_instance(ProjectInstance::unassigned(
                [id, 0, label],
                instance.printable,
                true,
                instance.transform(),
                None,
            ));
        }
    }
    extra_ids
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
