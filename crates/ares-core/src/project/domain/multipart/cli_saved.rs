use std::collections::BTreeMap;

use super::{
    PlateMetadata, Project, ProjectInstance,
    cli_stl::{CliModel, cli_used_filaments},
};
use crate::project::domain::SliceInfoPlate;
use crate::project::{domain::object_id::ObjectIdCounter, model_settings::PlateSettings};

/// Plate records from the last `.3mf` in a CLI positional list (`OrcaSlicer.cpp:1758`,
/// `bbs_3mf.cpp:2415-2423`): every `.3mf` clears and overwrites `plate_data_src`, while
/// non-`.3mf` inputs leave it untouched.
#[derive(Clone)]
pub(super) struct LastThreeMfPlates {
    pub(super) has_records: bool,
    pub(super) plate_ids: Vec<u32>,
    pub(super) settings: Vec<PlateSettings>,
    pub(super) slice_plates: Vec<SliceInfoPlate>,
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
    project.documents.slice_plates = last.slice_plates;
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
        let saved_plates: Vec<Vec<[u32; 3]>> = project
            .plates
            .iter()
            .map(|plate| plate.instances().to_vec())
            .collect();
        let mut objects = std::mem::take(&mut project.objects);
        let mut clones = 0;
        let mut import_extra_ids = 0u32;
        for model in models {
            clones += model.cli_clones();
            import_extra_ids += model.import_extra_ids();
            model.append(&mut objects);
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
