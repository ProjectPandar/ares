//! Window sliced-file export (`Plater::export_gcode_3mf`, `Plater.cpp:19666-19749`
//! at v2.5.5): the plate package data captured by the session slice, written
//! with `SkipModel | SplitModel | WithGcode` and no re-slice.

use super::super::saved_assets::PlateImages;
use super::super::{EffectivePlate, Sliced, write_package};
use super::custom_gcodes;
use super::member::sliced_member_snapshot;
use super::object_ids::print_object_id_for_plates;
use crate::project::export::placed_stl_model;
use crate::{ConfigOverrides, PlatePictures, Project, SliceError, WindowSliceSnapshot};

pub(crate) fn export_window_sliced_3mf(
    project: &Project,
    settings: Vec<u8>,
    slices: Vec<(u32, &WindowSliceSnapshot, Vec<u8>)>,
    pictures: Option<&PlatePictures>,
    auxiliary: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, SliceError> {
    if slices.is_empty() {
        return Err(crate::SliceError::InvalidInput(
            "sliced export requires a ready sliced plate".into(),
        ));
    }
    let selected = slices;
    let plate_count = project.plates().len().max(1);
    let plate_settings = EffectivePlate::for_project(project, &ConfigOverrides::default());
    let volumes: u32 = project
        .objects()
        .iter()
        .map(|object| object.volumes().len() as u32)
        .sum();
    let instances: u32 = project
        .objects()
        .iter()
        .map(|object| object.instances().len() as u32 + object.split_allocation.unwrap_or(0))
        .sum();
    let first_id = print_object_id_for_plates(
        project.objects().len() as u32,
        volumes,
        instances,
        plate_count as u32,
    ) + project.cli_repair_id_offset;
    let selected_plate = (selected.len() == 1).then_some(selected[0].0);
    let members: Vec<_> = selected
        .into_iter()
        .map(|(plate, snapshot, gcode)| {
            sliced_member_snapshot(
                snapshot,
                (plate, first_id),
                EffectivePlate::find(&plate_settings, plate),
                gcode,
            )
        })
        .collect();
    let (custom_plates, pause, template) = custom_gcodes::archive_inputs(project);
    let custom_gcodes =
        custom_gcodes::write_for_archive(&custom_plates, (&pause, &template), Some(&settings));
    let mut model = placed_stl_model(project, None, true)?;
    model.metadata = project.documents().model_metadata.clone();
    let cut_information = model.cut_information.take();
    let previews = pictures
        .map(|pictures| PlateImages::from_pictures(pictures, selected_plate))
        .transpose()?;
    let stored_members = crate::project::layer_height_profiles::stored_members(project.objects())?;
    write_package(
        &model.objects,
        (settings, &[]),
        Some(Sliced {
            members,
            plate_count: Some(plate_count),
            custom_gcodes,
            cover_targets: [None, None],
            model_metadata: Vec::new(),
            skip_model: true,
            mesh_resources: None,
            plate_settings,
        }),
        (
            &model.metadata,
            Vec::new(),
            previews,
            auxiliary,
            stored_members,
            None,
            None,
            None,
            project.documents().project_presets.clone(),
            cut_information,
            // SkipModel writes no object/part records, so bbs_3mf.cpp:8314 skips the
            // add_texture_displacement() call and writes no texture members.
            Vec::new(),
        ),
        (None, true, true),
    )
}
