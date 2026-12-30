use crate::SliceError;
use crate::project::model_settings::{Metadata, ObjectSettings};

use super::super::{Object, Part, SavedModel, deferred, saved_part::saved_part, source_offsets};
use super::instances;

pub(in crate::project::export) fn saved_model(
    (full_project, project): (&crate::Project, &crate::Project),
    source_filename: &str,
    full_cli_slice: bool,
    seed_unsliced_source_offsets: bool,
) -> Result<SavedModel, SliceError> {
    let offset_seeds = source_offsets::seeds(project, full_cli_slice, seed_unsliced_source_offsets);
    let documents = project.documents();
    let settings = &documents.model_settings.objects;
    let mut synthesized: std::collections::BTreeMap<u32, ObjectSettings> = settings
        .iter()
        .cloned()
        .map(|entry| (entry.id, entry))
        .collect();
    for object in project.objects() {
        synthesized
            .entry(object.id())
            .or_insert_with(|| ObjectSettings {
                id: object.id(),
                auto_drop: None,
                name: object.name().to_owned(),
                module: object.module().to_owned(),
                overrides: object.object_overrides().clone(),
                region_overrides: object.region_overrides().clone(),
                options: Vec::new(),
                substitutions: Vec::new(),
                parts: object
                    .volumes()
                    .iter()
                    .map(|volume| {
                        crate::project::model_settings::PartSettings::synthetic(volume.id())
                    })
                    .collect(),
            });
    }
    let backup_id_floor = if documents.bbl_family_3mf && !project.merged_saved_first {
        super::backup_id_floor(full_project)
    } else {
        0
    };
    let mut texture_members: Vec<(String, Vec<u8>)> = Vec::new();
    let mut volume_ordinal = 0usize;
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(object_index, object)| {
            let instances = object.instances();
            let settings = synthesized
                .get(&object.id())
                .ok_or_else(|| deferred("expected saved object settings"))?;
            let saved_instances = instances.iter().map(instances::saved_instance).collect();
            let mut options = settings.overrides.serialized_options()?;
            options.extend(settings.region_overrides.serialized_options()?);
            for entry in &settings.options {
                options
                    .entry(entry.key.clone())
                    .or_insert_with(|| entry.value.clone());
            }
            options.insert(
                "extruder".into(),
                object
                    .region_overrides()
                    .extruder
                    .map_or(1, |selector| selector.0)
                    .to_string(),
            );
            let parts: Vec<Part> = object
                .volumes()
                .iter()
                .enumerate()
                .map(|(volume_index, volume)| {
                    let mut part = saved_part(
                        volume,
                        full_cli_slice,
                        offset_seeds.contains(&(object.id(), volume_index)),
                    )?;
                    if !full_cli_slice
                        && !volume.mesh_stat_reset()
                        && let Some(settings) = settings.parts.get(volume_index)
                    {
                        part.mesh_stat = settings.mesh_stat.clone();
                    }
                    project_source_provenance(
                        &mut part,
                        source_filename,
                        object_index,
                        volume_index,
                    );
                    if let Some(texture) = volume.texture_displacement()
                        && texture.has_layers()
                    {
                        let id =
                            crate::project::domain::object_id::ObjectIdCounter::loaded_volume_id(
                                project.objects(),
                                volume_ordinal,
                            );
                        let (json_path, mut members) = texture.write(id);
                        part.metadata.push(Metadata {
                            key: "texture_displacement".into(),
                            value: json_path,
                        });
                        texture_members.append(&mut members);
                    }
                    volume_ordinal += 1;
                    Ok(part)
                })
                .collect::<Result<_, SliceError>>()?;
            let mut metadata: Vec<Metadata> = options
                .into_iter()
                .map(|(key, value)| Metadata { key, value })
                .collect();
            // bbs_3mf.cpp:8319-8321 writes the module name after the object
            // name and before its config keys.
            if !settings.module.is_empty() {
                metadata.insert(
                    0,
                    Metadata {
                        key: "module".into(),
                        value: settings.module.clone(),
                    },
                );
            }
            Ok(Object {
                name: object.name().to_owned(),
                creation_order: 0,
                backup_id: object.backup_id.filter(|_| documents.bbl_family_3mf),
                backup_id_floor,
                instances: saved_instances,
                // bbs_3mf.cpp:8324-8326 writes each object's own config
                // keys with the typed values re-serialized, sorted.
                metadata,
                // bbs_3mf.cpp:4502 reads the object flag and :8313 writes it back.
                auto_drop: if instances.is_empty() {
                    settings.auto_drop.as_deref().is_none_or(|v| v != "0")
                } else {
                    instances.iter().all(crate::ProjectInstance::auto_drop)
                },
                parts,
            })
        })
        .collect::<Result<_, SliceError>>()?;
    Ok(SavedModel {
        objects,
        metadata: documents.model_metadata.clone(),
        thumbnails: Vec::new(),
        cut_information: crate::project::cut_information::write(project.objects())?,
        cli_loaded_object_id: project.cli_loaded_object_id,
        cli_repair_id_offset: project.cli_repair_id_offset,
        saved_plate_count: project.cli_saved_plate_count,
        texture_members,
    })
}

fn project_source_provenance(
    part: &mut Part,
    filename: &str,
    object_index: usize,
    volume_index: usize,
) {
    if part.volume_type != crate::ProjectVolumeType::ModelPart {
        return;
    }
    // bbs_3mf.cpp:2360–2374 fills only unset indices on fallback.
    if part.source_file.is_empty() {
        part.source_file = filename.to_owned();
        if part.source_object == -1 {
            part.source_object = object_index as i32;
        }
        if part.source_volume == -1 {
            part.source_volume = volume_index as i32;
        }
    } else {
        part.strip_source_directory();
    }
}
