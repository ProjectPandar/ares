use std::collections::BTreeMap;

use super::{
    PlateMetadata, Project, ProjectInstance,
    cli_stl::{CliModel, cli_used_filaments, last_plain_plates},
};
use crate::project::domain::object_id::ObjectIdCounter;

impl Project {
    pub(super) fn merge_saved_project(mut project: Self, models: Vec<CliModel>) -> Self {
        if models.is_empty() {
            return project;
        }
        let cli_used_filaments = cli_used_filaments(&models);
        project.cli_used_filaments.extend(cli_used_filaments);
        project.merged_saved_first = true;
        let (width, depth) = crate::project::plate_dimensions(project.settings());
        let height = project.settings().printer.remaining.printable_height.0 as i32;
        project.merged_saved_plate_size = Some([width, depth, height]);
        // `Model::add_object` clones saved objects without carrying per-plate custom G-code.
        project.plates_custom_gcodes.clear();
        let count = models.len() as u32 + 1;
        if let Some(plates) = last_plain_plates(&models) {
            project.cli_plate_data_src_present = !plates.is_empty();
            project.plates = (1..=plates.len().max(1) as u32)
                .map(|id| PlateMetadata::new(id, Vec::new()))
                .collect();
            project.documents.model_settings.plates = plates;
            project.documents.plate_documents.clear();
        }
        let saved_object_ids: Vec<u32> = project.objects.iter().map(|object| object.id).collect();
        let saved_plates: Vec<Vec<[u32; 3]>> = project
            .plates
            .iter()
            .map(|plate| plate.instances().to_vec())
            .collect();
        let mut objects = std::mem::take(&mut project.objects);
        let mut clones = 0;
        for model in models {
            if let CliModel::Stl(stl) = &model {
                clones += u32::from(stl.cli_clone_count - 1);
            }
            model.append(&mut objects);
        }
        // The saved project is the first positional archive (`OrcaSlicer.cpp:1724-1768`);
        // its loaded objects keep their archive roles while appended fresh models
        // receive merged model identifiers.
        let mut labels =
            ObjectIdCounter::cli_merge(count, objects.iter().map(Into::into), clones, Some(0));
        labels.add_import_skips(project.import_skipped_ids);
        let mut new_identities = Vec::with_capacity(objects.len());
        let mut volume_id = 0;
        for (index, object) in objects.iter_mut().enumerate() {
            object.id = index as u32 + 1;
            labels.add_object_volumes(object.volumes.len());
            for volume in &mut object.volumes {
                volume.id = volume_id;
                volume.mesh_preparation.key = volume_id as i32;
                volume_id += 1;
            }
            let mut identities = Vec::with_capacity(object.instances.len());
            for (i, instance) in object.instances.iter_mut().enumerate() {
                // Every 3MF instance keeps the identifier it was saved with
                // (`bbs_3mf.cpp:2498`, `Model.hpp:1437-1442`).
                let allocated = labels.add_instance();
                let label = instance
                    .saved_identify_id()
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
        project.objects = objects;
        let old_to_new: BTreeMap<u32, usize> = saved_object_ids
            .iter()
            .enumerate()
            .map(|(index, &id)| (id, index))
            .collect();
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
        if plates.is_empty() {
            project.initialize_plate(new_identities.iter().flatten().copied().collect());
        } else {
            plates[0].extend(new_identities[saved_count..].iter().flatten().copied());
            for (index, instances) in plates.into_iter().enumerate() {
                project.replace_plate_instances(index, instances);
            }
        }
        project
    }
}
