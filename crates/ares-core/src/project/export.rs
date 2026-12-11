//! Headless branch of `bbs_3mf.cpp:6418`, `_save_model_to_file`.
mod geometry;
mod members;
mod mesh_resources;
mod project_settings;
mod saved_assets;
mod saved_presets;
mod scene;
mod sliced;
mod stl;
mod xml;
mod zip_records;

pub use saved_presets::CliUnsliced3mf;
pub use scene::export_project_3mf;
pub(crate) use scene::write as write_plater_project;
pub use sliced::{
    CliSavedSlicedProject, SavedSlicedReplacement, export_saved_sliced_3mf,
    export_saved_sliced_3mf_with_gcode, export_sliced_3mf, print_object_id,
};
pub use stl::{
    export_imported_stl_3mf, export_imported_stl_3mf_with_arrange_options,
    export_imported_stl_3mf_with_orientation, export_imported_stl_3mf_with_overrides,
};

use std::collections::BTreeMap;
use std::io::Cursor;

use md5::{Digest, Md5};
use zip::ZipWriter;

use crate::{LoadSettingsRequest, PresetCatalogHandle, SliceError};
pub(crate) use geometry::{SavedModel, placed_stl_model};
use mesh_resources::{MeshResources, ObjectEntry, object_entries};
pub(crate) use project_settings::{direct_stl_settings, erase_private_print_host_fields};
use saved_assets::{
    PREVIEW_REFERENCES, PlatePreviews, SMALL_PREVIEW, plate_gcode_checksum_name, plate_gcode_name,
    plate_json_name,
};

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
    plate_count: Option<usize>,
    custom_gcodes: Option<Vec<u8>>,
    cover_targets: [Option<String>; 2],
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
            plate_count: None,
            custom_gcodes: None,
            cover_targets: Default::default(),
            skip_model: false,
            auxiliary: Vec::new(),
            mesh_resources: None,
        }),
        (
            &orca_tag(model.orca_version.as_deref()),
            None,
            None,
            (None, None),
            None,
        ),
        None,
    )
}

/// The one loaded item the CLI and sliced exports keep: the opened file's `OrcaSlicer` tag.
fn orca_tag(version: Option<&str>) -> BTreeMap<String, String> {
    version
        .map(|version| ("OrcaSlicer".to_owned(), version.to_owned()))
        .into_iter()
        .collect()
}

type PlateMaps = (Option<String>, Option<String>);

type PackageMetadata<'a> = (
    &'a BTreeMap<String, String>,
    Option<u32>,
    Option<PlatePreviews>,
    PlateMaps,
    Option<(String, Vec<u8>)>,
);

fn write_package(
    objects: &[geometry::Object],
    settings: Vec<u8>,
    mut sliced: Option<Sliced>,
    (loaded_metadata, saved_instance_id, mut previews, plate_maps, layer_height_profile): PackageMetadata<'_>,
    scene: Option<&scene::SceneLayout<'_>>,
) -> Result<Vec<u8>, SliceError> {
    let sharing = sliced
        .as_mut()
        .and_then(|sliced| sliced.mesh_resources.take());
    let objects = object_entries(objects, sharing.as_ref());
    let skip_model = sliced.as_ref().is_some_and(|sliced| sliced.skip_model);
    let plate_count = sliced.as_ref().and_then(|sliced| sliced.plate_count);
    let custom_gcodes = sliced
        .as_mut()
        .and_then(|sliced| sliced.custom_gcodes.take());
    let cover_targets = sliced
        .as_mut()
        .map(|sliced| std::mem::take(&mut sliced.cover_targets))
        .unwrap_or_default();
    let (mut sliced, auxiliary) = sliced.map_or((None, Vec::new()), |sliced| {
        (Some(sliced.members), sliced.auxiliary)
    });
    let sliced_output = sliced.is_some();
    let model_settings = xml::model_settings(
        &objects,
        sliced.as_deref(),
        (
            saved_instance_id,
            previews.is_some(),
            &plate_maps,
            plate_count,
        ),
        scene,
        skip_model,
    )
    .into_bytes();
    let has_previews = previews.is_some()
        || sliced
            .as_ref()
            .is_some_and(|members| members.iter().any(|member| member.previews.is_some()));
    let mut entries = vec![(
        "[Content_Types].xml".to_owned(),
        xml::content_types().into_bytes(),
    )];
    if let Some(sliced) = &mut sliced {
        for member in sliced {
            if let Some(PlatePreviews {
                primary,
                small,
                secondary,
            }) = member.previews.take()
            {
                entries.push((PREVIEW_REFERENCES[0].1.to_owned(), primary));
                entries.push((SMALL_PREVIEW.to_owned(), small));
                entries.extend(
                    PREVIEW_REFERENCES[1..]
                        .iter()
                        .zip(secondary)
                        .map(|((_, path), bytes)| (path.to_string(), bytes)),
                );
            }
            entries.push((plate_json_name(member.plate), member.plate_json.clone()));
        }
    }
    if let Some(PlatePreviews {
        primary,
        small,
        secondary,
    }) = previews.take()
    {
        entries.push((PREVIEW_REFERENCES[0].1.to_owned(), primary));
        entries.push((SMALL_PREVIEW.to_owned(), small));
        entries.extend(
            PREVIEW_REFERENCES[1..]
                .iter()
                .zip(secondary)
                .map(|((_, path), bytes)| (path.to_string(), bytes)),
        );
    }
    // bbs_3mf.cpp:7404,7437,7465: SkipModel writes no object resources, build items, object
    // files or their relationships.
    let model_objects = if skip_model { &[][..] } else { &objects[..] };
    entries.push((
        MODEL.to_owned(),
        xml::main_model(model_objects, loaded_metadata, &cover_targets).into_bytes(),
    ));
    if !skip_model {
        entries.push((
            "3D/_rels/3dmodel.model.rels".to_owned(),
            xml::relationships(objects.iter().map(|object| object.path.as_str())).into_bytes(),
        ));
    }
    entries.extend(
        model_objects
            .iter()
            .map(|object| (object.path.clone(), xml::mesh_model(object).into_bytes())),
    );
    if let Some(custom_gcodes) = custom_gcodes {
        entries.push(("Metadata/custom_gcode_per_layer.xml".into(), custom_gcodes));
    }
    // bbs_3mf.cpp:6690: the stored layer-height profiles precede the project settings.
    entries.extend(layer_height_profile);
    entries.push((SETTINGS.to_owned(), settings));
    if let Some(scene) = scene {
        entries.extend(scene.layer_height_profiles());
        entries.extend(scene.cut_information()?);
    }
    let (slice_info, filament_sequence) = if let Some(sliced) = sliced {
        let slice_info = xml::slice_info_many(&sliced).into_bytes();
        let filament_sequence =
            xml::filament_sequence(&sliced, plate_count.unwrap_or(sliced.len()));
        // bbs_3mf.cpp:6789-6822 writes all checksums before any G-code.
        for member in &sliced {
            entries.push((
                plate_gcode_checksum_name(member.plate),
                format!("{:X}", Md5::digest(&member.gcode)).into_bytes(),
            ));
        }
        // bbs_3mf.cpp:9005-9026 stages G-code in parallel. Keep plate-index
        // order in Ares so the archive doesn't depend on scheduling.
        let mut paths = Vec::with_capacity(sliced.len());
        for member in sliced {
            let path = plate_gcode_name(member.plate);
            paths.push(path.clone());
            entries.push((path, member.gcode));
        }
        entries.push((
            "Metadata/_rels/model_settings.config.rels".to_owned(),
            xml::gcode_relationship(paths.iter().map(String::as_str)).into_bytes(),
        ));
        (slice_info, filament_sequence)
    } else if let Some(scene) = scene {
        (
            xml::slice_info_header().into_bytes(),
            scene.filament_sequence(),
        )
    } else {
        (
            xml::slice_info_header().into_bytes(),
            b"{\"plate_1\":{\"nozzle_sequence\":[],\"optimal_assignment\":[],\"sequence\":[]}}"
                .to_vec(),
        )
    };
    entries.extend([
        ("Metadata/model_settings.config".to_owned(), model_settings),
        ("Metadata/slice_info.config".to_owned(), slice_info),
        (
            "Metadata/filament_sequence.json".to_owned(),
            filament_sequence,
        ),
    ]);
    entries.extend(auxiliary);
    entries.push((
        "_rels/.rels".to_owned(),
        xml::root_relationships(has_previews, sliced_output).into_bytes(),
    ));
    if sliced_output {
        let stream = members::write_members(ZipWriter::new_stream(Vec::new()), entries)?;
        let mut bytes = stream.into_inner();
        zip_records::write_native_fields(&mut bytes)?;
        Ok(bytes)
    } else {
        members::write_members(ZipWriter::new(Cursor::new(Vec::new())), entries)
            .map(Cursor::into_inner)
    }
}

pub(super) fn invalid(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(reason.into())
}

fn deferred(reason: &str) -> SliceError {
    invalid(format!("unsupported 3MF export: {reason}"))
}
