use std::collections::BTreeMap;

use super::{
    PlateMetadata, Project, ProjectInstance,
    cli_stl::{CliModel, cli_used_filaments},
};
use crate::project::{
    domain::{ProjectObject, ProjectVolume, object_id::ObjectIdCounter},
    model_settings::{ObjectSettings, PlateSettings},
};

/// Plate records from the last `.3mf` in a CLI positional list (`OrcaSlicer.cpp:1758`,
/// `bbs_3mf.cpp:2415-2423`): every `.3mf` clears and overwrites `plate_data_src`, while
/// non-`.3mf` inputs leave it untouched.
#[derive(Clone)]
pub(super) struct LastThreeMfPlates {
    pub(super) has_records: bool,
    pub(super) plate_ids: Vec<u32>,
    pub(super) settings: Vec<PlateSettings>,
}

pub(super) fn last_plain_plates(models: &[CliModel]) -> Option<LastThreeMfPlates> {
    models.iter().rev().find_map(CliModel::plain_plates)
}

pub(super) fn apply_last_plates(
    project: &mut Project,
    last: LastThreeMfPlates,
    instances: Vec<[u32; 3]>,
) {
    project.has_plate_records = last.has_records;
    project.cli_plate_records_cleared = !last.has_records;
    project.cli_saved_plate_count = if last.has_records {
        last.plate_ids.len() as u32
    } else {
        0
    };
    project.documents.model_settings.plates = last.settings;
    if !last.has_records || last.plate_ids.is_empty() {
        project.initialize_plate(instances);
        return;
    }
    let mut plates: Vec<PlateMetadata> = last
        .plate_ids
        .into_iter()
        .map(|id| PlateMetadata::new(id, Vec::new()))
        .collect();
    plates[0] = PlateMetadata::new(plates[0].id(), instances);
    project.replace_plates(plates);
}

impl Project {
    pub(crate) fn merge_saved_project(mut project: Self, models: Vec<CliModel>) -> Self {
        if models.is_empty() {
            return project;
        }
        let trailing_plates = last_plain_plates(&models);
        let cli_used_filaments = cli_used_filaments(&models);
        project.cli_used_filaments.extend(cli_used_filaments);
        project.merged_saved_first = true;
        project.clear_cli_bbl_3mf();
        if project.documents().bbl_family_3mf && project.merged_saved_plate_size.is_none() {
            let (width, depth) = crate::project::plate_dimensions(project.settings());
            let height = project.settings().printer.remaining.printable_height.0 as i32;
            project.merged_saved_plate_size = Some([width, depth, height]);
        }
        // `Model::add_object` clones saved objects without carrying per-plate custom G-code.
        project.plates_custom_gcodes.clear();
        let count = models.len() as u32 + 1;
        let saved_object_ids: Vec<u32> = project.objects.iter().map(|object| object.id).collect();
        let saved_volume_ids: Vec<Vec<u32>> = project
            .objects
            .iter()
            .map(|object| object.volumes.iter().map(|volume| volume.id()).collect())
            .collect();
        let saved_mesh_keys: Vec<Vec<i32>> = project
            .objects
            .iter()
            .map(|object| {
                object
                    .volumes
                    .iter()
                    .map(|volume| volume.mesh_sharing_key_value())
                    .collect()
            })
            .collect();
        let trailing_mesh_keys: Vec<Vec<Vec<i32>>> = models
            .iter()
            .map(|model| {
                let keys = |objects: &[ProjectObject]| {
                    objects
                        .iter()
                        .map(|object| {
                            object
                                .volumes()
                                .iter()
                                .map(|volume| volume.mesh_sharing_key_value())
                                .collect()
                        })
                        .collect::<Vec<Vec<i32>>>()
                };
                match model {
                    CliModel::Saved(project) => keys(&project.objects),
                    model => {
                        let mut objects = Vec::new();
                        model.clone().append(&mut objects);
                        keys(&objects)
                    }
                }
            })
            .collect();
        let saved_plates: Vec<Vec<[u32; 3]>> = project
            .plates
            .iter()
            .map(|plate| plate.instances().to_vec())
            .collect();
        let mut objects = std::mem::take(&mut project.objects);
        let mut trailing_saved = Vec::new();
        let mut trailing_saved_spans = Vec::new();
        let mut clones = 0;
        let mut import_extra_ids = 0u32;
        for model in models {
            clones += model.cli_clones();
            import_extra_ids += model.import_extra_ids();
            match model {
                CliModel::Saved(project) => {
                    let project = *project;
                    let source = TrailingSaved {
                        object_ids: project.objects.iter().map(|object| object.id).collect(),
                        volume_ids: project
                            .objects
                            .iter()
                            .map(|object| object.volumes.iter().map(|volume| volume.id()).collect())
                            .collect(),
                        settings: project.documents().model_settings.objects.clone(),
                    };
                    trailing_saved.push(source);
                    let start = objects.len();
                    objects.extend(project.objects);
                    trailing_saved_spans.push(start..objects.len());
                }
                model => model.append(&mut objects),
            }
        }
        for object in &mut objects {
            object.backup_id = None;
        }
        // The saved project is the first positional archive (`OrcaSlicer.cpp:1724-1768`);
        // its loaded objects keep their archive roles while appended fresh models
        // receive merged model identifiers.
        let mut labels = ObjectIdCounter::cli_merge(count, &objects, clones, Some(0));
        labels.add_import_skips(
            project.import_skipped_ids.last().copied().unwrap_or(0) + import_extra_ids,
        );
        let mut new_identities = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            labels.add_object_volumes(object.volumes.len());
            for volume in &mut object.volumes {
                volume.id = volume_id;
                volume_id += 1;
            }
            let mut identities = Vec::with_capacity(object.instances.len());
            for (i, instance) in object.instances.iter_mut().enumerate() {
                // Only the first plate record per object carries a loaded
                // label (`bbs_3mf.cpp:5002`, applied at `:2498`); later
                // instances use the merged model allocation.
                let allocated = labels.add_instance();
                let label = instance
                    .loaded_label_id()
                    .filter(|&id| id != 0)
                    .unwrap_or(allocated);
                let identity = [object.id, i as u32, label];
                *instance = ProjectInstance::new(
                    identity,
                    instance.printable,
                    instance.auto_drop,
                    instance.transform,
                );
                identities.push(identity);
            }
            labels.add_layer_height_profile();
            object.import_instances.clone_from(&object.instances);
            new_identities.push(identities);
        }
        let saved_count = saved_object_ids.len();
        seed_trailing_sources(&mut objects, saved_count, &trailing_saved_spans);
        let mut next_mesh_key = 0_i32;
        let key_groups = std::iter::once(saved_mesh_keys)
            .chain(trailing_mesh_keys)
            .flatten();
        for (object, keys) in objects.iter_mut().zip(key_groups) {
            remap_mesh_keys(object, keys, &mut next_mesh_key);
        }
        let old_to_new: BTreeMap<u32, usize> = saved_object_ids
            .iter()
            .enumerate()
            .map(|(index, &id)| (id, index))
            .collect();
        let saved_parts: BTreeMap<(u32, u32), u32> = saved_object_ids
            .iter()
            .zip(&saved_volume_ids)
            .flat_map(|(&old_object, old_volumes)| {
                let object = &objects[old_to_new[&old_object]];
                old_volumes
                    .iter()
                    .zip(&object.volumes)
                    .map(move |(&old_volume, volume)| ((old_object, old_volume), volume.id()))
            })
            .collect();
        {
            let documents = project.documents_mut();
            let mut settings = std::mem::take(&mut documents.model_settings.objects);
            for entry in &mut settings {
                remap_settings_ids(entry, &old_to_new, &saved_parts);
            }
            append_trailing_settings(&objects, &mut settings, trailing_saved, saved_count);
            documents.model_settings.objects = settings;
        }
        project.objects = objects;
        let mut plates: Vec<Vec<[u32; 3]>> = saved_plates
            .iter()
            .map(|instances| {
                instances
                    .iter()
                    .filter_map(|instance| {
                        let index = *old_to_new.get(&instance[0])?;
                        new_identities
                            .get(index)?
                            .get(instance[1] as usize)
                            .copied()
                    })
                    .collect()
            })
            .collect();
        if let Some(last) = trailing_plates {
            let all = new_identities.iter().flatten().copied().collect();
            apply_last_plates(&mut project, last, all);
        } else if plates.is_empty() {
            project.initialize_plate(new_identities.iter().flatten().copied().collect());
        } else {
            plates[0].extend(new_identities[saved_count..].iter().flatten().copied());
            for (index, instances) in plates.into_iter().enumerate() {
                project.replace_plate_instances(index, instances);
            }
        }
        labels.finish_merged_loaded(count, Some(0));
        project.cli_loaded_object_id = labels.value();
        project
    }
}

struct TrailingSaved {
    object_ids: Vec<u32>,
    volume_ids: Vec<Vec<u32>>,
    settings: Vec<ObjectSettings>,
}

fn append_trailing_settings(
    objects: &[ProjectObject],
    entries: &mut Vec<ObjectSettings>,
    trailing: Vec<TrailingSaved>,
    saved_count: usize,
) {
    let mut offset = saved_count;
    for source in trailing {
        let old_to_new: BTreeMap<u32, usize> = source
            .object_ids
            .iter()
            .enumerate()
            .map(|(index, &id)| (id, offset + index))
            .collect();
        let parts: BTreeMap<(u32, u32), u32> = source
            .object_ids
            .iter()
            .zip(&source.volume_ids)
            .flat_map(|(&old_object, old_volumes)| {
                let object = &objects[old_to_new[&old_object]];
                old_volumes
                    .iter()
                    .zip(&object.volumes)
                    .map(move |(&old_volume, volume)| ((old_object, old_volume), volume.id()))
            })
            .collect();
        for mut entry in source.settings {
            if old_to_new.contains_key(&entry.id) {
                remap_settings_ids(&mut entry, &old_to_new, &parts);
                entries.push(entry);
            }
        }
        offset += source.object_ids.len();
    }
}

fn seed_trailing_sources(
    objects: &mut [ProjectObject],
    saved_count: usize,
    trailing_saved_spans: &[std::ops::Range<usize>],
) {
    for (index, object) in objects.iter_mut().enumerate().skip(saved_count) {
        if trailing_saved_spans
            .iter()
            .any(|span| span.contains(&index))
        {
            continue;
        }
        let source_file = if object.source_model_path().is_empty() {
            object.name().to_owned()
        } else {
            object.source_model_path().to_owned()
        };
        for (volume_index, volume) in object.volumes.iter_mut().enumerate() {
            seed_trailing_source(volume, &source_file, volume_index);
        }
    }
}

fn seed_trailing_source(volume: &mut ProjectVolume, source_file: &str, volume_index: usize) {
    let source = &mut volume.source_provenance;
    if source.input_file.is_empty() {
        source.input_file = source_file.to_owned();
        source.object_index = 0;
        source.volume_index = volume_index as i32;
    }
}

fn remap_mesh_keys(object: &mut ProjectObject, keys: Vec<i32>, next_key: &mut i32) {
    let mut input_keys = BTreeMap::new();
    for (volume, old_key) in object.volumes.iter_mut().zip(keys) {
        let key = shared_key(&mut input_keys, next_key, old_key);
        volume.set_mesh_sharing_key(key);
    }
}

fn shared_key(keys: &mut BTreeMap<i32, i32>, next_key: &mut i32, old_key: i32) -> i32 {
    if let Some(&key) = keys.get(&old_key) {
        return key;
    }
    let key = *next_key;
    *next_key += 1;
    keys.insert(old_key, key);
    key
}

fn remap_settings_ids(
    entry: &mut ObjectSettings,
    old_to_new: &BTreeMap<u32, usize>,
    saved_parts: &BTreeMap<(u32, u32), u32>,
) {
    let old_id = entry.id;
    let Some(&index) = old_to_new.get(&old_id) else {
        return;
    };
    entry.id = index as u32 + 1;
    for part in &mut entry.parts {
        if let Some(&id) = saved_parts.get(&(old_id, part.id)) {
            part.id = id;
        }
    }
}
