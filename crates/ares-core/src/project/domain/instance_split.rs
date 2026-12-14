//! `bbs_3mf.cpp:2140-2185`: the other-vendor instance split. For a
//! non-bbl, non-published file an object with more than one instance
//! becomes one object per extra instance: originals keep instance 0,
//! copies append at the model end in pop-back order, each copy keeping
//! its split-time name (the file stem when it was the only object,
//! otherwise the XML name attribute).

use std::collections::BTreeMap;

use super::{Project, ProjectInstance, ProjectModel, ProjectObject};

type InstanceLabels = BTreeMap<(u32, usize), u32>;
type XmlNames = BTreeMap<u32, String>;

impl Project {
    pub(crate) fn split_multi_instance_objects(
        &mut self,
        stem: &str,
        xml_names: &XmlNames,
        labels: &InstanceLabels,
    ) -> Vec<(u32, u32)> {
        let single_root = self.objects.len() == 1;
        let mut source_ids: Vec<u32> = self.objects.iter().map(|object| object.id).collect();
        source_ids.sort_unstable();
        let mut next_id = source_ids
            .iter()
            .max()
            .copied()
            .unwrap_or_default()
            .saturating_add(1);
        let mut copies: Vec<(u32, ProjectObject)> = Vec::new();
        let mut created: Vec<(u32, u32)> = Vec::new();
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
                copies.push((
                    source_id,
                    make_copy(
                        &self.objects[position],
                        name.clone(),
                        label,
                        next_id,
                        &popped,
                    ),
                ));
                created.push((next_id, source_id));
                next_id = next_id.saturating_add(1);
            }
        }
        for (source_id, copy) in copies {
            let new_id = copy.id;
            self.objects.push(copy);
            insert_after_source(&mut self.models, source_id, new_id);
        }
        created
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
    label: u32,
    next_id: u32,
    popped: &ProjectInstance,
) -> ProjectObject {
    let instance = ProjectInstance::new(
        [next_id, 0, label],
        popped.printable,
        popped.auto_drop,
        popped.transform,
    );
    ProjectObject::new(
        source.source_model_path.clone(),
        next_id,
        (
            name,
            source.module.clone(),
            source.object_overrides.clone(),
            source.region_overrides.clone(),
        ),
        source.volumes.clone(),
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
