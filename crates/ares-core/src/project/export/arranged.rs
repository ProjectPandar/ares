use super::geometry::{PlainWriterMembers, SavedModel};
use super::saved_presets::assign_geometric;
use super::{
    EffectivePlate, MeshResources, SavedPlate, Sliced, SlicedMembers, invalid, write_package, xml,
};
use crate::{PresetCatalogHandle, SliceError};

/// Full multi-plate STL model and per-plate geometric instance lists captured
/// before single-plate slicing (`OrcaSlicer.cpp:8070-8110`, `bbs_3mf.cpp:8450-8540`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ArrangedExportLayout {
    Saved {
        model: SavedModel,
        plates: Vec<Vec<(usize, u32, u32)>>,
        plate_settings: Vec<EffectivePlate>,
        stored_members: Vec<(String, Vec<u8>)>,
        mesh_resources: Option<MeshResources>,
    },
    Stl {
        model: SavedModel,
        plates: Vec<Vec<(usize, u32, u32)>>,
    },
}

pub(crate) fn arranged_export_layout(
    project: &mut crate::Project,
    filename: &str,
    overrides: &crate::ConfigOverrides,
) -> Result<ArrangedExportLayout, SliceError> {
    let saved_project =
        project.merged_saved_first && !project.documents().model_settings.objects.is_empty();
    if saved_project {
        let mut keys = std::collections::BTreeMap::new();
        let mut next_key = 0_i32;
        for object in project.objects_mut() {
            for volume in object.volumes_mut() {
                let source = &volume.source_provenance;
                let key = shared_key(
                    &mut keys,
                    &mut next_key,
                    (
                        volume.source_model_path().to_owned(),
                        source.input_file.clone(),
                        source.object_index,
                        source.volume_index,
                    ),
                );
                volume.set_mesh_sharing_key(key);
            }
        }
    }
    let plates = arranged_plate_instances(project);
    if saved_project {
        let mesh_resources = MeshResources::for_project(project, true);
        let mut model = super::geometry::saved_model((project, project), filename, true, false)?;
        // Multi-input CLI loading into a fresh Model drops the leading project's root metadata
        // and restored object backup IDs.
        model.metadata.clear();
        for object in &mut model.objects {
            object.backup_id = None;
        }
        let mut plate_settings = EffectivePlate::for_project(project, overrides);
        for (index, instances) in plates.iter().enumerate() {
            if let Some(setting) = plate_settings
                .iter_mut()
                .find(|setting| setting.plate_id == index as u32 + 1)
            {
                setting.instances.clone_from(instances);
            }
        }
        let stored_members = PlainWriterMembers::from_project(project)?.stored_members;
        Ok(ArrangedExportLayout::Saved {
            model,
            plates,
            plate_settings,
            stored_members,
            mesh_resources,
        })
    } else {
        Ok(ArrangedExportLayout::Stl {
            model: super::geometry::placed_stl_model(project, None, true)?,
            plates,
        })
    }
}

fn arranged_plate_instances(project: &crate::Project) -> Vec<Vec<(usize, u32, u32)>> {
    let mut plates = (0..project.plates().len().max(1))
        .map(|_| SavedPlate::plain(Vec::new()))
        .collect::<Vec<_>>();
    assign_geometric(project, &mut plates);
    plates.into_iter().map(|plate| plate.instances).collect()
}

pub fn export_arranged_sliced_3mf(
    (mut plates, inputs): (Vec<crate::SlicedStlPlate>, usize),
    catalog: Option<&PresetCatalogHandle>,
    model_metadata: &[(String, String)],
    (min_save, arranged): (bool, bool),
) -> Result<Vec<u8>, SliceError> {
    let mut archives = Vec::with_capacity(plates.len());
    let mut model: Option<SavedModel> = None;
    let mut model_bases = Vec::with_capacity(plates.len());
    let mut arranged_layout: Option<ArrangedExportLayout> = None;
    for plate in &mut plates {
        let mut archive = plate
            .processed
            .archive
            .take()
            .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
        if arranged_layout.is_none() {
            arranged_layout = archive.arranged_layout.take();
        }
        if archive.filament_color.is_empty()
            && let Some(color) = plate.processed.result.extruder_colors.first()
        {
            archive.filament_color.clone_from(color);
        }
        let base = model.as_ref().map_or(0, |model| model.objects.len());
        if let Some(plate_model) = archive.stl_model.take() {
            if let Some(model) = &mut model {
                model.objects.extend(plate_model.objects);
            } else {
                model = Some(plate_model);
            }
        }
        model_bases.push(base);
        archives.push((plate.id, archive));
    }
    let (stored_members, saved_sharing, layout_mesh_resources) = match arranged_layout.as_mut() {
        Some(ArrangedExportLayout::Saved {
            stored_members,
            mesh_resources,
            ..
        }) => (std::mem::take(stored_members), true, mesh_resources.take()),
        _ => (Vec::new(), false, None),
    };
    let (model, max_identify_id, total_plates, plate_count, plate_settings) =
        resolve_arranged_model(
            arranged_layout,
            model,
            &archives,
            &model_bases,
            plates.len(),
        )?;
    let keep_unarranged = arranged || model.saved_plate_count > 0;
    if !keep_unarranged {
        for (_, archive) in &mut archives {
            archive.plate_instances.clear();
        }
    }
    // PartPlate.cpp:8422 allocates PrintObject IDs after the final arranged
    // ModelInstance; the copied STL object contributes object/config/volume/
    // instance/profile IDs before the first PrintObject, and each additional
    // PartPlate plus Print costs four IDs (PartPlate.cpp:6589-6605).
    // Only several inputs are merged into another model (+2 IDs, OrcaSlicer.cpp:4040-4055),
    // and OrcaSlicer.cpp:5619-5627 skips `Model original_model` (-2 IDs) when
    // arrange does not run.
    let constructed_plates = if arranged || model.saved_plate_count == 0 {
        total_plates as u32
    } else {
        total_plates.saturating_sub(1) as u32
    };
    let mut next_print_object_id = if inputs == 1 {
        max_identify_id + model.cli_repair_id_offset + 9 + 4 * total_plates as u32
            - if arranged { 0 } else { 2 }
    } else {
        model.cli_loaded_object_id + 7 + 4 * (constructed_plates + model.saved_plate_count)
            - if arranged { 0 } else { 2 }
    };
    let sliced = archives
        .iter()
        .zip(&plates)
        .zip(&model_bases)
        .map(|(((plate, archive), source), base)| {
            let plate_first_id = next_print_object_id;
            next_print_object_id += archive.objects.len() as u32;
            let object_ids =
                plate_object_ids(keep_unarranged, &plate_settings, *plate, archive, *base);
            SlicedMembers {
                plate: *plate,
                object_ids,
                plate_json: xml::plate_json(archive, plate_first_id, None),
                slice_info: xml::slice_info(archive, &source.processed, *plate, None, catalog)
                    .into_bytes(),
                filament_map: archive
                    .sequence_map
                    .as_ref()
                    .unwrap_or(&archive.resolved_filament_map)
                    .clone(),
                filament_sequence: archive.filament_sequence.clone(),
                enable_filament_dynamic_map: archive.enable_filament_dynamic_map,
                plate_maps: super::PlateMaps::default(),
                gcode: source.processed.gcode.clone(),
                statistics: archive.statistics.clone(),
            }
        })
        .collect();
    let loaded_metadata = &model.metadata;
    let custom_gcodes = {
        let (plates, pause, template) = &archives[0].1.custom_gcodes;
        super::sliced::custom_gcodes::write_for_archive(
            plates,
            (pause, template),
            Some(archives[0].1.project_settings.as_slice()),
        )
    };
    write_package(
        &model.objects,
        (archives[0].1.project_settings.clone(), &[]),
        Some(Sliced {
            members: sliced,
            plate_count,
            custom_gcodes,
            cover_targets: Default::default(),
            model_metadata: model_metadata.to_vec(),
            skip_model: min_save,
            mesh_resources: if saved_sharing {
                layout_mesh_resources
            } else {
                MeshResources::for_clones(&model.objects)
            },
            plate_settings,
        }),
        (
            loaded_metadata,
            Vec::new(),
            None,
            &[],
            stored_members,
            None,
            None,
            None,
            Vec::new(),
            model.cut_information,
        ),
        (
            None,
            min_save,
            true,
            crate::project::export::ProjectExportMode::Project,
        ),
    )
}

type ResolvedArrangedModel = (SavedModel, u32, usize, Option<usize>, Vec<EffectivePlate>);

fn resolve_arranged_model(
    arranged_layout: Option<ArrangedExportLayout>,
    model: Option<SavedModel>,
    archives: &[(u32, crate::SlicedArchive)],
    model_bases: &[usize],
    sliced_plates: usize,
) -> Result<ResolvedArrangedModel, SliceError> {
    if let Some(layout) = arranged_layout {
        let max_id = match &layout {
            ArrangedExportLayout::Saved { plates, .. }
            | ArrangedExportLayout::Stl { plates, .. } => plates
                .iter()
                .flat_map(|instances| instances.iter().map(|(_, _, id)| *id))
                .max()
                .expect("arranged archive has model instances"),
        };
        let (model, plates, plate_settings, plate_count) = match layout {
            ArrangedExportLayout::Saved {
                model,
                plates,
                plate_settings,
                ..
            } => {
                let count = plates.len();
                (model, plates, plate_settings, Some(count))
            }
            ArrangedExportLayout::Stl { model, plates } => {
                let count = plates.len();
                (model, plates, Vec::new(), Some(count))
            }
        };
        let total = plates.len();
        let settings = if plate_settings.is_empty() {
            plates
                .into_iter()
                .enumerate()
                .map(|(index, instances)| EffectivePlate {
                    plate_id: index as u32 + 1,
                    name: String::new(),
                    locked: false,
                    map_mode: crate::ProjectFilamentMapMode::AutoForFlush,
                    maps: Default::default(),
                    options: Vec::new(),
                    manual_head: false,
                    manual_volume: false,
                    bed_type: None,
                    print_sequence: None,
                    json_bed_type: "",
                    instances,
                })
                .collect()
        } else {
            plate_settings
        };
        return Ok((model, max_id, total, plate_count, settings));
    }
    let model = model.ok_or_else(|| invalid("sliced export requires captured STL model"))?;
    let mut identify_ids = vec![None; model.objects.len()];
    for ((_, archive), base) in archives.iter().zip(model_bases) {
        for object in &archive.objects {
            let model_index = base
                .checked_add(object.model_index)
                .filter(|&index| index < model.objects.len())
                .ok_or_else(|| invalid("captured plate does not match model objects"))?;
            if model.objects[model_index].name != object.name {
                return Err(invalid("captured plate does not match model objects"));
            }
            let id = identify_ids
                .get_mut(model_index)
                .ok_or_else(|| invalid("captured plate does not match model objects"))?;
            if id.replace(object.identify_ids.clone()).is_some() {
                return Err(invalid("captured plate does not match model objects"));
            }
        }
    }
    if identify_ids
        .iter()
        .any(|ids| ids.as_ref().is_none_or(Vec::is_empty))
    {
        return Err(invalid("captured plate does not match model objects"));
    }
    let max_id = identify_ids
        .iter()
        .flatten()
        .flat_map(|ids| ids.iter())
        .max()
        .copied()
        .expect("arranged archive has model instances");
    Ok((model, max_id, sliced_plates, None, Vec::new()))
}

fn plate_object_ids(
    arranged: bool,
    plate_settings: &[EffectivePlate],
    plate: u32,
    archive: &crate::SlicedArchive,
    base: usize,
) -> Vec<(usize, u32, u32)> {
    if !arranged {
        return Vec::new();
    }
    if let Some(record) = EffectivePlate::find(plate_settings, plate) {
        return record.instances.clone();
    }
    archive
        .objects
        .iter()
        .flat_map(|object| {
            let model_index = base + object.model_index;
            object
                .identify_ids
                .iter()
                .enumerate()
                .map(move |(instance_index, identify_id)| {
                    (model_index, instance_index as u32, *identify_id)
                })
        })
        .collect()
}

fn shared_key(
    keys: &mut std::collections::BTreeMap<(String, String, i32, i32), i32>,
    next_key: &mut i32,
    old_key: (String, String, i32, i32),
) -> i32 {
    if let Some(&key) = keys.get(&old_key) {
        return key;
    }
    let key = *next_key;
    *next_key += 1;
    keys.insert(old_key, key);
    key
}
