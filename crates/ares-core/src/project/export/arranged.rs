use super::geometry::SavedModel;
use super::{
    DEFAULT_SLICED_FILAMENT_MAP, Sliced, SlicedMembers, invalid, orca_tag, write_package, xml,
};
use crate::{PresetCatalogHandle, SliceError};

pub fn export_arranged_sliced_3mf(
    mut plates: Vec<crate::SlicedStlPlate>,
    catalog: Option<&PresetCatalogHandle>,
    model_metadata: &[(String, String)],
) -> Result<Vec<u8>, SliceError> {
    let mut archives = Vec::with_capacity(plates.len());
    let mut model: Option<SavedModel> = None;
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
        if let Some(plate_model) = archive.stl_model.take() {
            if let Some(model) = &mut model {
                model.objects.extend(plate_model.objects);
            } else {
                model = Some(plate_model);
            }
        }
        archives.push((plate.id, archive));
    }
    let model = model.ok_or_else(|| invalid("sliced export requires captured STL model"))?;
    let mut identify_ids = vec![None; model.objects.len()];
    for (_, archive) in &archives {
        for object in &archive.objects {
            let model_index = model
                .objects
                .iter()
                .position(|candidate| candidate.name == object.name)
                .ok_or_else(|| invalid("captured plate does not match model objects"))?;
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
    // instance/profile IDs before the first PrintObject.
    let first_print_object_id = identify_ids
        .iter()
        .flatten()
        .flat_map(|ids| ids.iter())
        .max()
        .copied()
        .expect("arranged archive has model instances")
        + 19;
    let sliced = archives
        .iter()
        .zip(&plates)
        .map(|((plate, archive), source)| SlicedMembers {
            plate: *plate,
            object_ids: archive
                .objects
                .iter()
                .flat_map(|object| {
                    let model_index = model
                        .objects
                        .iter()
                        .position(|candidate| candidate.name == object.name)
                        .expect("captured plate object has a model geometry");
                    object.identify_ids.iter().enumerate().map(
                        move |(instance_index, identify_id)| {
                            (model_index, instance_index as u32, *identify_id)
                        },
                    )
                })
                .collect(),
            plate_json: xml::plate_json(archive, first_print_object_id + source.id - 1, 0, None),
            slice_info: xml::slice_info(
                archive,
                &source.processed,
                *plate,
                DEFAULT_SLICED_FILAMENT_MAP,
                catalog,
            )
            .into_bytes(),
            filament_map: archive
                .sequence_map
                .as_ref()
                .unwrap_or(&archive.resolved_filament_map)
                .clone(),
            filament_sequence: archive.filament_sequence.clone(),
            plate_maps: super::PlateMaps::default(),
            gcode: source.processed.gcode.clone(),
            previews: None,
        })
        .collect();
    write_package(
        &model.objects,
        archives[0].1.project_settings.clone(),
        Some(Sliced {
            members: sliced,
            plate_count: None,
            custom_gcodes: None,
            cover_targets: Default::default(),
            model_metadata: model_metadata.to_vec(),
            skip_model: false,
            auxiliary: Vec::new(),
            mesh_resources: None,
            plate_settings: Vec::new(),
        }),
        (
            &orca_tag(model.orca_version.as_deref()),
            Vec::new(),
            None,
            (None, None),
            Vec::new(),
            None,
            None,
            None,
        ),
        None,
    )
}
