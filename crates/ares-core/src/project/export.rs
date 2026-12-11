//! Headless branch of `bbs_3mf.cpp:6418`, `_save_model_to_file`.
mod geometry;
mod json_float;
mod mesh_resources;
mod package;
mod project_settings;
mod saved_assets;
mod saved_presets;
mod scene;
mod sliced;
mod stl;
mod xml;
mod zip_records;

use package::{SavedPlate, write_package};
pub use saved_presets::CliUnsliced3mf;
pub use scene::export_project_3mf;
pub(crate) use scene::write as write_plater_project;
pub use sliced::{
    CliSavedSlicedProject, SavedSlicedReplacement, export_saved_sliced_3mf,
    export_saved_sliced_3mf_with_gcode, export_sliced_3mf, print_object_id,
};
pub use stl::{
    export_imported_stl_3mf, export_imported_stl_3mf_with_orientation,
    export_imported_stl_3mf_with_overrides,
};

use crate::{LoadSettingsRequest, PresetCatalogHandle, SliceError};
pub(crate) use geometry::{SavedModel, placed_stl_model};
use mesh_resources::{MeshResources, ObjectEntry};
pub(crate) use project_settings::{direct_stl_settings, erase_private_print_host_fields};
use saved_assets::PlatePreviews;

const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/project_settings.config";
const BAMBU_VERSION: &str = "02.08.01.55";
const DEFAULT_SLICED_FILAMENT_MAP: &[i32] = &[1];

pub(crate) fn write_project_settings_raw(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
    saved: bool,
) -> Result<Vec<u8>, SliceError> {
    project_settings::write_raw(raw, saved)
}

/// The G-code members of a sliced package. `skip_model` is `SaveStrategy::SkipModel`
/// (`bbs_3mf.cpp:6328`), set by the CLI `--min-save` (`OrcaSlicer.cpp:8402-8403`) and by
/// `Plater::send_gcode` (`Plater.cpp:21240`).
struct Sliced {
    members: Vec<SlicedMembers>,
    skip_model: bool,
    auxiliary: Vec<(String, Vec<u8>)>,
    mesh_resources: Option<MeshResources>,
}

struct SlicedMembers {
    plate: u32,
    object_ids: Vec<(usize, u32, u32)>,
    plate_json: Vec<u8>,
    gcode: Vec<u8>,
    slice_info: Vec<u8>,
    filament_map: Vec<i32>,
    logical_filament: u32,
    filament_maps: Option<Vec<i32>>,
    previews: Option<PlatePreviews>,
}

/// Export one ordinary mesh or saved project as a headless unsliced FFF project. The model and
/// presets are already in memory; the filename is only a model/source label.
pub fn export_3mf(
    input: &[u8],
    filename: &str,
    presets: LoadSettingsRequest<'_>,
) -> Result<Vec<u8>, SliceError> {
    CliUnsliced3mf::admit(input, filename)?.export(presets)
}

pub fn export_arranged_sliced_3mf(
    mut plates: Vec<crate::SlicedStlPlate>,
    catalog: Option<&PresetCatalogHandle>,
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
            plate_json: xml::plate_json(archive, first_print_object_id + source.id - 1, 0),
            slice_info: xml::slice_info(
                archive,
                &source.processed,
                *plate,
                DEFAULT_SLICED_FILAMENT_MAP,
                (None, catalog),
            )
            .into_bytes(),
            filament_map: DEFAULT_SLICED_FILAMENT_MAP.to_vec(),
            logical_filament: 0,
            filament_maps: None,
            gcode: source.processed.gcode.clone(),
            previews: None,
        })
        .collect();
    write_package(
        &model.objects,
        archives[0].1.project_settings.clone(),
        Some(Sliced {
            members: sliced,
            skip_model: false,
            auxiliary: Vec::new(),
            mesh_resources: None,
        }),
        (
            model.orca_version.as_deref(),
            Vec::new(),
            &model.thumbnails,
            Vec::new(),
            None,
        ),
        None,
    )
}

fn invalid(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(reason.into())
}

fn deferred(reason: &str) -> SliceError {
    invalid(format!("unsupported 3MF export: {reason}"))
}
