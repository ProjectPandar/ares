//! `bbs_3mf.cpp:2140-2185`: the other-vendor instance split. For a
//! non-bbl, non-published file an object with more than one instance
//! becomes one object per extra instance: originals keep instance 0,
//! copies append at the model end in pop-back order, each copy keeping
//! its split-time name (the file stem when it was the only object,
//! otherwise the XML name attribute).

use super::object_id::ObjectIdCounter;
use super::{ProjectInstance, ProjectModel, ProjectObject};
use std::collections::{BTreeMap, BTreeSet};

type InstanceLabels = BTreeMap<(u32, usize), u32>;
type XmlNames = BTreeMap<u32, String>;

impl super::Project {
    pub(crate) fn split_loaded_objects(
        &mut self,
        filename: &str,
        build_object_ids: &[u32],
        xml_names: &XmlNames,
    ) -> usize {
        split_objects(
            &mut self.models,
            &mut self.objects,
            filename,
            build_object_ids,
            xml_names,
            None,
        )
    }
}

/// Split every multi-instance object before constructing the project.
pub(crate) fn split_objects(
    models: &mut [ProjectModel],
    objects: &mut Vec<ProjectObject>,
    filename: &str,
    build_object_ids: &[u32],
    xml_names: &XmlNames,
    settings: Option<&mut crate::project::model_settings::ModelSettings>,
) -> usize {
    if objects.iter().all(|object| object.instances.len() <= 1) {
        return 0;
    }
    let mut roots: Vec<_> = objects.iter().collect();
    roots.sort_by_key(|object| object.id());
    let labels = identify_labels(build_object_ids, &roots);
    let basename = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    split_with_labels(
        models,
        objects,
        (&filename_stem(filename), basename),
        xml_names,
        &labels,
        settings,
    )
}

fn split_with_labels(
    models: &mut [ProjectModel],
    objects: &mut Vec<ProjectObject>,
    (stem, source_file): (&str, &str),
    xml_names: &XmlNames,
    labels: &InstanceLabels,
    mut settings: Option<&mut crate::project::model_settings::ModelSettings>,
) -> usize {
    let single_root = objects.len() == 1;
    let mut source_ids: Vec<u32> = objects.iter().map(|object| object.id).collect();
    source_ids.sort_unstable();
    let mut next_id = source_ids
        .iter()
        .max()
        .copied()
        .unwrap_or_default()
        .saturating_add(1);
    let mut copies: Vec<(u32, usize, u32, ProjectObject)> = Vec::new();
    for source_id in source_ids {
        let Some(position) = objects.iter().position(|object| object.id == source_id) else {
            continue;
        };
        let name = copy_name(single_root, stem, xml_names, source_id);
        while objects[position].instances.len() > 1 {
            let popped = objects[position]
                .instances
                .pop()
                .expect("multi-instance object");
            let ordinal = objects[position].instances.len();
            let label = labels
                .get(&(source_id, ordinal))
                .copied()
                .unwrap_or_default();
            let object_index = objects.len() + copies.len();
            copies.push((
                source_id,
                ordinal,
                label,
                make_copy(
                    &objects[position],
                    name.clone(),
                    label,
                    next_id,
                    object_index,
                    source_file,
                    &popped,
                ),
            ));
            next_id = next_id.saturating_add(1);
        }
    }
    let count = copies.len();
    for (source_id, _ordinal, label, copy) in copies {
        let new_id = copy.id;
        if let Some(settings) = settings.as_deref_mut() {
            if let Some(mut entry) = settings
                .objects
                .iter()
                .find(|entry| entry.id == source_id)
                .cloned()
            {
                entry.id = new_id;
                entry.name.clone_from(&copy.name);
                for (part, volume) in entry.parts.iter_mut().zip(copy.volumes.iter()) {
                    part.source_provenance
                        .input_file
                        .clone_from(&volume.source_provenance.input_file);
                    part.source_provenance.object_index = volume.source_provenance.object_index;
                    part.source_provenance.volume_index = volume.source_provenance.volume_index;
                    part.source_provenance.offset = volume.source_provenance.offset;
                }
                settings.objects.push(entry);
            }
            for plate in &mut settings.plates {
                let Some(mut instance) = plate
                    .model_instances
                    .iter()
                    .find(|instance| {
                        let value = |key: &str| {
                            instance
                                .metadata
                                .iter()
                                .find(|entry| entry.key == key)
                                .map(|entry| entry.value.as_str())
                        };
                        value("object_id") == Some(source_id.to_string().as_str())
                    })
                    .cloned()
                else {
                    continue;
                };
                for entry in &mut instance.metadata {
                    match entry.key.as_str() {
                        "object_id" => entry.value = new_id.to_string(),
                        "instance_id" => entry.value = "0".to_owned(),
                        "identify_id" => entry.value = label.to_string(),
                        _ => {}
                    }
                }
                plate.model_instances.push(instance);
            }
        }
        objects.push(copy);
        insert_after_source(models, source_id, new_id);
    }
    count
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
    object_index: usize,
    source_file: &str,
    popped: &ProjectInstance,
) -> ProjectObject {
    let instance = ProjectInstance::new(
        [next_id, 0, label],
        popped.printable,
        popped.auto_drop,
        popped.transform,
    );
    // The importer names the new object's volumes after the split (:2179, :5479).
    let mut volumes = source.volumes.clone();
    for (index, volume) in volumes.iter_mut().enumerate() {
        volume.name = super::ProjectVolume::default_name(&name, index + 1);
        volume.source_provenance.input_file = source_file.to_owned();
        volume.source_provenance.object_index = object_index as i32;
        volume.source_provenance.volume_index = index as i32;
    }
    let mut copy = ProjectObject::new(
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
    );
    copy.component_model_files
        .clone_from(&source.component_model_files);
    copy.cut_identity.clone_from(&source.cut_identity);
    copy.multi_groove = source.multi_groove;
    copy.layer_config_ranges
        .clone_from(&source.layer_config_ranges);
    copy.layer_height_profile
        .clone_from(&source.layer_height_profile);
    copy.brim_points.clone_from(&source.brim_points);
    copy.config_edits.clone_from(&source.config_edits);
    copy
}

fn insert_after_source(models: &mut [ProjectModel], source_id: u32, new_id: u32) {
    for model in models {
        let Some(position) = model.object_ids.iter().position(|id| *id == source_id) else {
            continue;
        };
        model.object_ids.insert(position + 1, new_id);
    }
}

/// Plate `identify_id` allocation in upstream construction order
/// (`_create_object_instance` `bbs_3mf.cpp:4361`, the split at
/// `:2170-2185`, clone construction `Model.cpp:649-671`).
fn identify_labels(build_object_ids: &[u32], loaded: &[&ProjectObject]) -> InstanceLabels {
    let mut counter = ObjectIdCounter::model_read();
    let mut seen = BTreeSet::new();
    let mut ordinals: BTreeMap<u32, usize> = BTreeMap::new();
    let mut labels = InstanceLabels::new();
    for &object_id in build_object_ids {
        if seen.insert(object_id) {
            counter.add_object();
        }
        let ordinal = ordinals.entry(object_id).or_insert(0);
        let label = counter.add_instance();
        labels.insert((object_id, *ordinal), label);
        *ordinal += 1;
    }
    for loaded_object in loaded {
        let mut remaining = loaded_object.instances().len();
        while remaining > 1 {
            counter.add_object();
            for _ in 0..remaining {
                counter.add_instance();
            }
            counter.add_layer_height_profile();
            let label = counter.add_instance();
            labels.insert((loaded_object.id(), remaining - 1), label);
            for _ in loaded_object.volumes() {
                counter.add_volume();
            }
            remaining -= 1;
        }
    }
    labels
}

fn filename_stem(filename: &str) -> String {
    let basename = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let end = if basename.to_ascii_lowercase().ends_with(".3mf") {
        basename.len() - 4
    } else {
        basename
            .rfind('.')
            .filter(|index| *index > 0)
            .unwrap_or(basename.len())
    };
    basename[..end].to_owned()
}
