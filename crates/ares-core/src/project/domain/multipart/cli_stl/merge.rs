use crate::project::domain::{ImportedStl, Project, ProjectInstance, object_id::ObjectIdCounter};

use super::{CliModel, cli_used_filaments};

fn sharing_key(
    volume: &crate::ProjectVolume,
    sharing: &mut std::collections::HashMap<usize, i32>,
    next: &mut i32,
) -> i32 {
    let identity = volume.mesh().geometry_identity();
    if let Some(&key) = sharing.get(&identity) {
        return key;
    }
    let key = *next;
    *next += 1;
    sharing.insert(identity, key);
    key
}

impl Project {
    pub(crate) fn from_cli_stl_models(models: Vec<ImportedStl>) -> Self {
        Self::from_cli_models(models.into_iter().map(Into::into).collect())
    }

    pub(crate) fn from_cli_models(models: Vec<CliModel>) -> Self {
        Self::from_cli_models_with_splits(models, 0)
    }

    pub(crate) fn from_cli_models_with_splits(
        mut models: Vec<CliModel>,
        split_allocations: u32,
    ) -> Self {
        let load_warnings = models
            .iter()
            .flat_map(|model| model.load_warnings().iter().cloned())
            .collect::<Vec<_>>();
        if matches!(models.first(), Some(CliModel::Saved(_))) {
            let CliModel::Saved(project) = models.remove(0) else {
                unreachable!();
            };
            let mut project = Self::merge_saved_project(*project, models);
            project.documents.load_warnings.extend(load_warnings);
            return project;
        }
        let cli_used_filaments = cli_used_filaments(&models);
        let last_plates = super::super::cli_saved::last_plain_plates(&models);
        let saved_plate_count = last_plates.as_ref().map_or(0, |last| {
            if last.has_records {
                last.plate_ids.len() as u32
            } else {
                0
            }
        });
        // `OrcaSlicer.cpp:1742-1758,1995-1996`: a plain/foreign 3MF in position 0
        // loads its `Metadata/project_settings.config` into `m_print_config`.
        let first_plain_docs = match models.first() {
            Some(CliModel::Plain(first, _)) if !first.documents.project_settings_raw.is_empty() => {
                Some(first.documents.clone_shallow())
            }
            _ => None,
        };
        if models.len() == 1 {
            match models.pop().unwrap() {
                CliModel::Stl(model)
                    if model.cli_clone_count == 1
                        && model.extra_instance_transforms().is_empty() =>
                {
                    return Self::from_imported_stl(*model, Default::default(), Default::default());
                }
                model => models.push(model),
            }
        }
        let count = models.len() as u32;
        let last_amf_inches = matches!(
            models.last(),
            Some(CliModel::Amf {
                use_inches: true,
                ..
            })
        );
        let any_amf_inches = models.iter().any(|model| {
            matches!(
                model,
                CliModel::Amf {
                    use_inches: true,
                    ..
                }
            )
        });
        let single_amf = count == 1 && matches!(models.first(), Some(CliModel::Amf { .. }));
        let mut objects = Vec::with_capacity(models.len());
        let mut first_archive = None;
        let mut clones = 0;
        let mut import_extra_ids = 0u32;
        let mut repair_id_offset = 0u32;
        for (index, model) in models.into_iter().enumerate() {
            clones += model.cli_clones();
            import_extra_ids += model.import_extra_ids();
            repair_id_offset = repair_id_offset.saturating_add(model.repair_id_offset());
            if model.plain_plates().is_some() {
                first_archive.get_or_insert(index as u32);
            }
            let start = objects.len();
            let is_amf = matches!(model, CliModel::Amf { .. });
            model.append(&mut objects);
            // OrcaSlicer.cpp:4045 merges `m_models` via `Model::add_object(*o)`
            // (`Model.cpp:654`), which sets default `extruder = 1` on merged objects.
            if count > 1 && is_amf {
                super::objects::seed_merged_amf_extruder(&mut objects[start..]);
            }
        }
        // OrcaSlicer.cpp:1940–1967,4039–4056 clones within each input first.
        // Single inputs allocate every object and volume before default instances
        // (`Model::add_default_instances`, `Model.cpp:331`), and their clones after them.
        let single = count == 1 && clones == 0;
        let mut labels = if count == 1 {
            let mut labels = ObjectIdCounter::model_read();
            labels.add_import_skips(import_extra_ids);
            objects[..if single { objects.len() } else { 1 }]
                .iter()
                .for_each(|object| labels.add_object_volumes(object.volumes.len()));
            labels
        } else {
            let mut labels = ObjectIdCounter::cli_merge(count, &objects, clones, first_archive);
            labels.add_import_skips(split_allocations + import_extra_ids);
            labels
        };
        let mut instances = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        let mut next_sharing_key = 0_i32;
        let mut sharing = std::collections::HashMap::new();
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            let read_first = count == 1 && index == 0;
            if !single && !read_first {
                labels.add_object_volumes(object.volumes.len());
            }
            for volume in &mut object.volumes {
                volume.id = volume_id;
                let key = sharing_key(volume, &mut sharing, &mut next_sharing_key);
                volume.mesh_preparation.key = key;
                volume_id += 1;
            }
            for (i, instance) in object.instances.iter_mut().enumerate() {
                let first = read_first && i == 0;
                let label = labels.instance_label(instance, single && single_amf, first);
                let identity = [object.id, i as u32, label];
                *instance = ProjectInstance::new(
                    identity,
                    instance.printable,
                    instance.auto_drop,
                    instance.transform,
                );
                instances.push(identity);
            }
            if !single || index > 0 {
                labels.add_layer_height_profile();
            }
            object.import_instances.clone_from(&object.instances);
        }
        let name = objects
            .first()
            .map(|object| object.source_model_path.clone())
            .unwrap_or_default();
        let mut project = Self::from_stl_objects(&name, objects);
        project.cli_repair_id_offset = repair_id_offset;
        if let Some(mut documents) = first_plain_docs {
            documents.load_warnings = load_warnings;
            project.documents = documents;
        } else {
            project.documents.load_warnings = load_warnings;
        }
        if last_amf_inches {
            project.documents_mut().cli_bbl_3mf = true;
        }
        project.documents_mut().amf_inches_seen = any_amf_inches;
        if let Some(last) = last_plates {
            super::super::cli_saved::apply_last_plates(&mut project, last, instances);
        } else {
            project.initialize_plate(instances);
        }
        project.cli_saved_plate_count = saved_plate_count;
        if single_amf && last_amf_inches {
            project.import_scope = crate::project::domain::ImportScope::Unplated;
        }
        project.cli_used_filaments = cli_used_filaments;
        project.cli_loaded_object_id = if count == 1 {
            ObjectIdCounter::cli_loaded(1, project.objects(), clones, first_archive)
        } else {
            labels.finish_merged_loaded(count, first_archive);
            labels.value()
        };
        project
    }
}
