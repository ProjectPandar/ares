use super::geometry::SavedModel;
use super::{MeshResources, Sliced, SlicedMembers, invalid, write_package, xml};
use crate::{PresetCatalogHandle, SliceError};

pub fn export_arranged_sliced_3mf(
    (mut plates, inputs): (Vec<crate::SlicedStlPlate>, usize),
    catalog: Option<&PresetCatalogHandle>,
    model_metadata: &[(String, String)],
    (min_save, arranged): (bool, bool),
) -> Result<Vec<u8>, SliceError> {
    let mut archives = Vec::with_capacity(plates.len());
    let mut model: Option<SavedModel> = None;
    let mut model_bases = Vec::with_capacity(plates.len());
    for plate in &mut plates {
        let mut archive = plate
            .processed
            .archive
            .take()
            .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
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
        if !arranged {
            archive.plate_instances.clear();
        }
        model_bases.push(base);
        archives.push((plate.id, archive));
    }
    let model = model.ok_or_else(|| invalid("sliced export requires captured STL model"))?;
    let mut identify_ids = vec![None; model.objects.len()];
    for ((_, archive), base) in archives.iter().zip(&model_bases) {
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
    // PartPlate.cpp:8422 allocates PrintObject IDs after the final arranged
    // ModelInstance; the copied STL object contributes object/config/volume/
    // instance/profile IDs before the first PrintObject, and each additional
    // PartPlate plus Print costs four IDs (PartPlate.cpp:6589-6605).
    // Only several inputs are merged into another model (+2 IDs, OrcaSlicer.cpp:4040-4055),
    // and OrcaSlicer.cpp:5619-5627 skips `Model original_model` (-2 IDs) when
    // arrange does not run.
    let first_print_object_id = if inputs > 1 && model.cli_loaded_object_id > 0 {
        model.cli_loaded_object_id + 7 + 4 * (plates.len() as u32 + model.saved_plate_count)
            - if arranged { 0 } else { 2 }
    } else {
        identify_ids
            .iter()
            .flatten()
            .flat_map(|ids| ids.iter())
            .max()
            .copied()
            .expect("arranged archive has model instances")
            + if inputs > 1 { 11 } else { 9 }
            + 4 * plates.len() as u32
            - if arranged { 0 } else { 2 }
    };
    let sliced = archives
        .iter()
        .zip(&plates)
        .zip(&model_bases)
        .map(|(((plate, archive), source), base)| SlicedMembers {
            plate: *plate,
            object_ids: if arranged {
                archive
                    .objects
                    .iter()
                    .flat_map(|object| {
                        let model_index = base + object.model_index;
                        object.identify_ids.iter().enumerate().map(
                            move |(instance_index, identify_id)| {
                                (model_index, instance_index as u32, *identify_id)
                            },
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            },
            plate_json: xml::plate_json(archive, first_print_object_id + source.id - 1, None),
            slice_info: xml::slice_info(archive, &source.processed, *plate, None, catalog)
                .into_bytes(),
            filament_map: archive
                .sequence_map
                .as_ref()
                .unwrap_or(&archive.resolved_filament_map)
                .clone(),
            filament_sequence: archive.filament_sequence.clone(),
            plate_maps: super::PlateMaps::default(),
            gcode: source.processed.gcode.clone(),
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
            plate_count: None,
            custom_gcodes,
            cover_targets: Default::default(),
            model_metadata: model_metadata.to_vec(),
            skip_model: min_save,
            mesh_resources: MeshResources::for_clones(&model.objects),
            plate_settings: Vec::new(),
        }),
        (
            loaded_metadata,
            Vec::new(),
            None,
            Vec::new(),
            Vec::new(),
            None,
            None,
            None,
            Vec::new(),
            model.cut_information,
        ),
        (None, min_save),
    )
}
