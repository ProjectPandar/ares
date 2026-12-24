//! `bbs_3mf.cpp:2140-2185`: the other-vendor instance split. For a
//! non-bbl, non-published file an object with more than one instance
//! becomes one object per extra instance: originals keep instance 0,
//! copies append at the model end in pop-back order, each copy keeping
//! its split-time name (the file stem when it was the only object,
//! otherwise the XML name attribute).

use std::collections::BTreeMap;

use crate::{OrcaInt, options::RegionOptionOverrides};

use super::{Project, ProjectInstance, ProjectModel, ProjectObject};

type InstanceLabels = BTreeMap<(u32, usize), u32>;
type XmlNames = BTreeMap<u32, String>;

impl Project {
    pub(crate) fn split_multi_instance_objects(
        &mut self,
        stem: &str,
        xml_names: &XmlNames,
        labels: &InstanceLabels,
    ) -> usize {
        let single_root = self.objects.len() == 1;
        let mut source_ids: Vec<u32> = self.objects.iter().map(|object| object.id).collect();
        source_ids.sort_unstable();
        let mut copies: Vec<(u32, ProjectObject)> = Vec::new();
        for source_id in source_ids {
            let Some(position) = self
                .objects
                .iter()
                .position(|object| object.id == source_id)
            else {
                continue;
            };
            let name = copy_name(single_root, stem, xml_names, source_id);
            while self.objects[position].instances.len() > 1 {
                let popped = self.objects[position]
                    .instances
                    .pop()
                    .expect("multi-instance object");
                let ordinal = self.objects[position].instances.len();
                let label = labels
                    .get(&(source_id, ordinal))
                    .copied()
                    .unwrap_or_default();
                let first_volume_id =
                    self.allocate_volume_ids(self.objects[position].volumes.len());
                let next_id = self.allocate_object_id();
                copies.push((
                    source_id,
                    make_copy(
                        &self.objects[position],
                        name.clone(),
                        (next_id, label, first_volume_id),
                        &popped,
                    ),
                ));
            }
        }
        let count = copies.len();
        for (source_id, copy) in copies {
            let new_id = copy.id;
            self.objects.push(copy);
            insert_after_source(&mut self.models, source_id, new_id);
        }
        count
    }
}

fn copy_name(single_root: bool, stem: &str, xml_names: &XmlNames, source_id: u32) -> String {
    if single_root {
        stem.to_owned()
    } else {
        xml_names.get(&source_id).cloned().unwrap_or_default()
    }
}

fn make_copy(
    source: &ProjectObject,
    name: String,
    (next_id, label, first_volume_id): (u32, u32, u32),
    popped: &ProjectInstance,
) -> ProjectObject {
    let instance = ProjectInstance::unassigned(
        [next_id, 0, label],
        popped.printable,
        popped.auto_drop,
        popped.transform,
        None,
    );
    // The importer names the new object's volumes after the split (:2179, :5479).
    let mut volumes = source.volumes.clone();
    for (index, volume) in volumes.iter_mut().enumerate() {
        volume.id = first_volume_id.saturating_add(index as u32);
        volume.name = super::ProjectVolume::default_name(&name, index + 1);
    }
    ProjectObject::new(
        source.source_model_path.clone(),
        next_id,
        (
            name,
            source.module.clone(),
            source.object_overrides.clone(),
            source.region_overrides.clone(),
        ),
        volumes,
        vec![instance],
    )
}

fn insert_after_source(models: &mut [ProjectModel], source_id: u32, new_id: u32) {
    for model in models {
        let Some(position) = model.object_ids.iter().position(|id| *id == source_id) else {
            continue;
        };
        model.object_ids.insert(position + 1, new_id);
    }
}

pub(crate) fn split_third_party_copies(
    models: &mut [ProjectModel],
    objects: &mut Vec<ProjectObject>,
    stem: &str,
    xml_names: &BTreeMap<u32, String>,
) -> Vec<(u32, u32, u32)> {
    if !objects.iter().any(|object| object.instances.len() > 1) {
        return Vec::new();
    }
    let single_root = objects.len() == 1;
    let mut counter = super::object_id::ObjectIdCounter::model_read();
    for object in objects.iter() {
        counter.add_object();
        for _ in 0..object.instances.len() {
            counter.add_instance();
        }
    }
    let mut source_ids: Vec<u32> = objects.iter().map(|object| object.id).collect();
    source_ids.sort_unstable();
    let mut next_id = source_ids
        .iter()
        .max()
        .copied()
        .unwrap_or_default()
        .saturating_add(1);
    let mut copies = Vec::new();
    for source_id in source_ids {
        let Some(position) = objects.iter().position(|object| object.id == source_id) else {
            continue;
        };
        let name = if single_root {
            stem.to_owned()
        } else {
            xml_names.get(&source_id).cloned().unwrap_or_default()
        };
        while objects[position].instances.len() > 1 {
            let remaining = objects[position].instances.len();
            let remaining_u32 = remaining as u32;
            objects[position].split_allocation_extra += remaining_u32 + 2;
            let instance = objects[position].instances.pop().unwrap();
            counter.add_object();
            for _ in 0..remaining {
                counter.add_instance();
            }
            counter.add_layer_height_profile();
            let label = counter.add_instance();
            for _ in &objects[position].volumes {
                counter.add_volume();
            }
            let mut copied = objects[position].clone();
            copied.id = next_id;
            copied.name.clone_from(&name);
            copied.object_overrides = Default::default();
            copied.region_overrides = RegionOptionOverrides {
                extruder: Some(OrcaInt(1)),
                ..Default::default()
            };
            copied.instances = vec![ProjectInstance::new(
                [next_id, 0, label],
                instance.printable,
                instance.auto_drop,
                instance.transform,
            )];
            copied.import_instances = copied.instances.clone();
            copied.split_allocation_extra = 0;
            for volume in &mut copied.volumes {
                volume.name.clone_from(&copied.name);
                volume.region_overrides = Default::default();
                volume.source_provenance = Default::default();
                volume.other_options = Vec::new();
            }
            copies.push((source_id, next_id, copied, label));
            next_id = next_id.saturating_add(1);
        }
    }
    let mut split = Vec::with_capacity(copies.len());
    for (source_id, new_id, copy, label) in copies {
        objects.push(copy);
        for model in models.iter_mut() {
            if let Some(position) = model.object_ids.iter().position(|id| *id == source_id) {
                model.object_ids.insert(position + 1, new_id);
            }
        }
        split.push((source_id, new_id, label));
    }
    split
}
