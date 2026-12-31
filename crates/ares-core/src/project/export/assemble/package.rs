use std::path::Path;

use crate::{
    CliModel, Project, SliceError,
    project::{ProjectInstance, ProjectVolume, model_settings::Metadata},
};

use super::super::{SavedPlate, geometry, project_settings, write_project_settings_raw};
use super::AssembleExportRequest;

pub(super) fn load_cli_models(
    inputs: &[(&[u8], &str)],
    selected_plate: Option<u32>,
    load_filament_ids: &[i32],
) -> Result<Vec<CliModel>, SliceError> {
    let mut models = Vec::with_capacity(inputs.len());
    for (index, (input, filename)) in inputs.iter().enumerate() {
        let ext = Path::new(filename).extension().and_then(|e| e.to_str());
        let model = match ext {
            Some(ext) if ext.eq_ignore_ascii_case("3mf") => {
                match CliModel::plain_3mf_selected(input, filename, index == 0, selected_plate)? {
                    CliModel::Plain(mut project, source) => {
                        project.normalize_plain_3mf_for_assemble(filename);
                        CliModel::Plain(project, source)
                    }
                    CliModel::Saved(mut project) if !project.documents().bbl_family_3mf => {
                        project.normalize_plain_3mf_for_assemble(filename);
                        CliModel::Plain(project, None)
                    }
                    CliModel::Saved(mut project) => {
                        project.seed_missing_part_sources(filename);
                        CliModel::Saved(project)
                    }
                    other => other,
                }
            }
            Some(ext) if ext.eq_ignore_ascii_case("obj") => CliModel::obj(input, filename)?,
            Some(ext) if ext.eq_ignore_ascii_case("amf") => CliModel::amf(input, filename)?.0,
            Some(ext) if ext.eq_ignore_ascii_case("drc") => CliModel::drc(input, filename)?,
            _ => crate::ImportedStl::read(input, filename)?.into(),
        };
        let slot = load_filament_ids.get(index).copied().filter(|&id| id > 0);
        models.push(if slot.is_some() {
            model.with_cli_filament_slot(slot)
        } else {
            model
        });
    }
    Ok(models)
}

pub(super) fn unsliced_settings(
    project: &Project,
    request: &AssembleExportRequest<'_>,
) -> Result<Vec<u8>, SliceError> {
    if request.saved_project || request.mixed_saved_project {
        let mut raw = project.documents().project_settings_raw.clone();
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            &raw,
            request.overrides,
            project.documents().bbl_family_3mf,
        )?;
        crate::project::settings_export::prepare_flush(
            project,
            &mut raw,
            &preparation,
            request.overrides,
            project.cli_filament_count(),
        )?;
        raw.complete_filament_variant_defaults(false)?;
        project_settings::normalize_export_settings(&mut raw);
        write_project_settings_raw(&raw)
    } else {
        let raw =
            project_settings::unsliced_stl_settings(project, request.uptodate, request.overrides)?;
        write_project_settings_raw(&raw)
    }
}

type BuiltObjects = (Vec<geometry::Object>, Vec<(String, Vec<u8>)>);

pub(super) fn build_objects(project: &Project) -> Result<BuiltObjects, SliceError> {
    let assembled = project.is_cli_assembled();
    let mut texture_members: Vec<(String, Vec<u8>)> = Vec::new();
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let mut metadata = project
                .object_metadata(index)
                .into_iter()
                .filter(|item| item.key != "extruder")
                .map(|item| (item.key, item.value))
                .collect::<std::collections::BTreeMap<_, _>>()
                .into_iter()
                .map(|(key, value)| Metadata { key, value })
                .collect::<Vec<_>>();
            if let Some(extruder) = object.region_overrides().extruder {
                metadata.push(Metadata {
                    key: "extruder".into(),
                    value: extruder.0.to_string(),
                });
            }
            metadata.sort_by(|left, right| left.key.cmp(&right.key));
            let parts = object
                .volumes()
                .iter()
                .map(|volume| {
                    let mut part = build_part(volume, object.name(), assembled)?;
                    let id = volume
                        .texture_displacement()
                        .map(|texture| texture.native_volume_id())
                        .unwrap_or_else(|| {
                            geometry::texture_volume_id(project, object.id(), volume.id())
                        });
                    geometry::attach_texture_displacement(
                        &mut part,
                        volume,
                        id,
                        &mut texture_members,
                    );
                    Ok(part)
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            Ok(geometry::Object {
                name: object.name().to_owned(),
                backup_id: None,
                backup_id_floor: 0,
                creation_order: object.id(),
                instances: object
                    .instances()
                    .iter()
                    .map(|instance| geometry::Instance {
                        transform: instance.transform(),
                        printable: instance.printable(),
                        assemble: instance.assemble(),
                    })
                    .collect(),
                parts,
                metadata,
                auto_drop: object.instances().iter().all(ProjectInstance::auto_drop),
            })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    Ok((objects, texture_members))
}

fn build_part(
    volume: &ProjectVolume,
    fallback_name: &str,
    assembled: bool,
) -> Result<geometry::Part, SliceError> {
    let mut part = geometry::model_part(volume);
    part.apply_loaded_source(&volume.source_provenance);
    part.strip_source_directory();
    if part.source_file.is_empty() && volume.volume_type() == crate::ProjectVolumeType::ModelPart {
        let raw = if !volume.source_model_path().is_empty() {
            volume.source_model_path()
        } else if !volume.name().is_empty() {
            volume.name()
        } else {
            fallback_name
        };
        part.source_file = Path::new(raw)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(raw)
            .to_owned();
    }
    if !part.source_file.is_empty() {
        if part.source_object < 0 {
            part.source_object = 0;
        }
        if part.source_volume < 0 {
            part.source_volume = 0;
        }
    }
    if assembled {
        if volume.volume_type() == crate::ProjectVolumeType::ModelPart {
            part.mesh.source_offset = volume.local_mesh_center_shift();
        }
        for (offset, loaded) in part
            .mesh
            .source_offset
            .iter_mut()
            .zip(volume.source_provenance.offset)
        {
            *offset = loaded.unwrap_or(*offset);
        }
    } else if let [Some(x), Some(y), Some(z)] = volume.source_provenance.offset {
        part.mesh.source_offset = [x, y, z];
    } else {
        part.mesh.source_offset = volume.stl_source_offset().map(f64::from);
    }
    let mut config_meta = geometry::volume_config_metadata(volume)?;
    for entry in &mut config_meta {
        if entry.key == "extruder" && entry.value == "0" {
            entry.value = "1".to_owned();
        }
    }
    part.metadata.extend(config_meta);
    part.mesh_stat = Some(volume.mesh().repair_statistics().clone());
    Ok(part)
}

pub(super) fn target_plates(
    selection: i32,
    plate_count: usize,
    plate_records: &[SavedPlate],
) -> Vec<u32> {
    if selection == 0 {
        (1..=plate_count as u32)
            .filter(|&id| {
                plate_records
                    .get((id - 1) as usize)
                    .is_some_and(|plate| !plate.instances.is_empty())
            })
            .collect()
    } else if selection > 0 && (selection as usize) <= plate_count {
        if plate_records
            .get((selection - 1) as usize)
            .is_some_and(|plate| !plate.instances.is_empty())
        {
            vec![selection as u32]
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    }
}

pub(super) fn collect_plate_records(project: &Project) -> Vec<SavedPlate> {
    let docs = &project.documents().model_settings.plates;
    let mut records = Vec::new();
    for (plate_idx, plate) in project.plates().iter().enumerate() {
        let metadata = docs
            .iter()
            .find(|record| {
                record
                    .metadata
                    .iter()
                    .rfind(|m| m.key == "plater_id")
                    .and_then(|m| m.value.parse::<u32>().ok())
                    == Some(plate.id())
            })
            .or_else(|| docs.get(plate_idx))
            .map_or(&[][..], |record| record.metadata.as_slice());
        let instances = plate
            .instances()
            .iter()
            .filter_map(|entry| {
                let obj_idx = project.objects().iter().position(|o| o.id() == entry[0])?;
                let inst_idx = project.objects()[obj_idx]
                    .instances()
                    .iter()
                    .position(|i| i.instance_id() == entry[1])?;
                let identify = if entry[2] != 0 {
                    entry[2]
                } else {
                    project.objects()[obj_idx].instances()[inst_idx]
                        .saved_identify_id()
                        .unwrap_or(0)
                };
                Some((obj_idx, inst_idx as u32, identify))
            })
            .collect();
        records.push(SavedPlate::from_metadata(instances, metadata));
    }
    if records.is_empty() && !project.objects().is_empty() {
        let instances = project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(obj_idx, object)| {
                object
                    .instances()
                    .iter()
                    .enumerate()
                    .map(move |(inst_idx, inst)| {
                        (
                            obj_idx,
                            inst_idx as u32,
                            inst.saved_identify_id().unwrap_or(0),
                        )
                    })
            })
            .collect();
        records.push(SavedPlate::from_metadata(instances, &[]));
    }
    records
}

pub(super) fn saved_plates_for_unsliced(
    project: &Project,
    plate_records: Vec<SavedPlate>,
    overrides: &crate::ConfigOverrides,
) -> Vec<SavedPlate> {
    let effective = super::super::EffectivePlate::for_project(project, overrides);
    plate_records
        .into_iter()
        .enumerate()
        .map(|(index, mut plate)| {
            if let Some(effective) = effective.get(index) {
                plate.bed_type.clone_from(&effective.bed_type);
                if plate.name.is_empty() {
                    plate.name.clone_from(&effective.name);
                }
                plate.locked = effective.locked;
                plate.maps.clone_from(&effective.maps);
                plate.options.clone_from(&effective.options);
                plate.map_mode = effective.map_mode;
            }
            plate
        })
        .collect()
}

pub(super) fn arrange_project(
    project: Project,
    req: &super::CliAssembleExportRequest<'_>,
    saved_first: bool,
    selected_plate: Option<u32>,
    preparation: &crate::options::flush_matrix::PreparationContext,
) -> Result<Project, SliceError> {
    if saved_first && matches!(req.arrange, crate::CliArrangeMode::Force) {
        if let Some(plate) = selected_plate {
            Ok(crate::plater::arrange_cli_project_plate(
                project,
                plate,
                (req.allow_rotations, None, req.align_to_y_axis),
                (0, &[]),
                (Some((preparation, req.overrides)), true),
            )?
            .0)
        } else {
            crate::plater::arrange_cli_saved_project(
                project,
                (req.allow_rotations, None, req.align_to_y_axis),
                Some((preparation, req.overrides)),
            )
        }
    } else {
        Ok(crate::plater::arrange_cli_stl_with_options_prepared(
            project,
            crate::project::assembly::AssemblyArrangeOptions {
                allow_rotations: req.allow_rotations,
                align_to_y_axis: req.align_to_y_axis,
                ..Default::default()
            },
            (preparation, req.overrides),
        )?
        .0)
    }
}
