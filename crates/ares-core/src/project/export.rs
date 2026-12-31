//! Headless branch of `bbs_3mf.cpp:6418`, `_save_model_to_file`.
mod arranged;
mod backup;
pub(in crate::project::export) type BackupOutput = (Vec<u8>, Vec<(String, Vec<u8>)>);
pub(in crate::project::export) type PackageInput<'a> =
    (&'a [geometry::Object], (Vec<u8>, &'a [(String, String)]));
pub(in crate::project::export) use backup::BackupMembers;
mod assemble;
pub(crate) mod geometry;
mod members;
mod mesh_resources;
mod package;
pub(crate) use package::json_bed_type;
use package::{EffectivePlate, SavedPlate};
mod project_settings;
mod saved_assets;
mod saved_presets;
mod scene;
pub(crate) mod sliced;
mod stl;
pub(crate) mod window_stl;
mod xml;
mod zip_records;

pub use arranged::export_arranged_sliced_3mf;
pub(crate) use arranged::{ArrangedExportLayout, arranged_export_layout};
pub use assemble::{
    AssembleArchiveAssets, AssembleExportRequest, CliAssembleExportRequest,
    export_assembled_project_3mf, export_cli_assemble_3mf,
};
pub(crate) use backup::{BackupWrite, write_backup};
pub(crate) use saved_assets::archive_auxiliaries;
pub use saved_presets::CliUnsliced3mf;
pub(crate) use saved_presets::sliced_plate_instances;
pub use scene::export_project_3mf;
pub(crate) use scene::{ProjectExportMode, ProjectExtras, write as write_plater_project};
pub(crate) use sliced::export_window_sliced_3mf;
pub use sliced::{
    CliSavedSlicedProject, SavedSlicedReplacement, export_saved_sliced_3mf,
    export_saved_sliced_3mf_with_gcode, export_sliced_3mf, print_object_id,
    print_object_id_for_project,
};
pub use stl::{
    export_imported_stl_3mf, export_imported_stl_3mf_with_arrange_options,
    export_imported_stl_3mf_with_orientation, export_imported_stl_3mf_with_overrides,
    export_imported_stl_3mf_with_refresh, export_imported_stl_models_3mf,
    export_imported_stl_models_3mf_with_arrange_options,
    export_imported_stl_models_3mf_with_custom_gcodes, validate_stl_preset_stages,
};
pub use window_stl::{WindowStlExport, WindowStlFile, WindowStlTarget};

use std::collections::BTreeMap;
use std::io::Cursor;

use md5::{Digest, Md5};
use zip::ZipWriter;

use crate::{LoadSettingsRequest, SliceError};
pub(crate) use geometry::{SavedModel, placed_plain_model, placed_stl_model};
use mesh_resources::{MeshResources, ObjectEntry, object_entries};
pub(in crate::project) use project_settings::complete_print_compatible_printers;
pub(crate) use project_settings::{
    append_auto_process_preset, complete_preset_groups, direct_stl_settings,
    erase_private_print_host_fields, normalize_export_settings, write_preset_config,
    write_process_preset,
};
use saved_assets::{
    PlateImages, plate_gcode_checksum_name, plate_gcode_name, plate_json_name,
    plate_statistics_name,
};

const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/project_settings.config";
const BAMBU_VERSION: &str = "02.08.01.55";
const DEFAULT_SLICED_FILAMENT_MAP: &[i32] = &[1];

pub(crate) fn write_project_settings_raw(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Result<Vec<u8>, SliceError> {
    project_settings::write_raw(raw)
}

/// Serializes the window `full_config_secure` settings bytes, the same
/// serializer Save Project and Generic 3MF use.
pub(crate) fn write_secure_project_settings(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Result<Vec<u8>, SliceError> {
    project_settings::write_secure(raw)
}

/// The G-code members of a sliced package. `skip_model` is `SaveStrategy::SkipModel`
/// (`bbs_3mf.cpp:6328`), set by the CLI `--min-save` (`OrcaSlicer.cpp:8402-8403`) and by
/// `Plater::send_gcode` (`Plater.cpp:21240`).
pub(super) struct Sliced {
    members: Vec<SlicedMembers>,
    plate_count: Option<usize>,
    custom_gcodes: Option<Vec<u8>>,
    cover_targets: [Option<String>; 2],
    model_metadata: Vec<(String, String)>,
    skip_model: bool,
    mesh_resources: Option<MeshResources>,
    plate_settings: Vec<EffectivePlate>,
}

struct SlicedMembers {
    plate: u32,
    object_ids: Vec<(usize, u32, u32)>,
    plate_json: Vec<u8>,
    gcode: Vec<u8>,
    statistics: Option<Vec<u8>>,
    slice_info: Vec<u8>,
    filament_map: Vec<i32>,
    filament_sequence: Vec<u32>,
    enable_filament_dynamic_map: bool,
    plate_maps: PlateMaps,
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

type PlateMaps = (Option<Vec<i32>>, Option<String>);

fn map_values(values: &[i32]) -> String {
    values
        .iter()
        .map(i32::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

type SavedPlates<'a> = (
    &'a [SavedPlate],
    Option<&'a PlateImages>,
    Option<usize>,
    Option<&'a str>,
    &'a [EffectivePlate],
);

pub(in crate::project::export) type PackageMetadata<'a> = (
    &'a BTreeMap<String, String>,
    Vec<SavedPlate>,
    Option<PlateImages>,
    &'a [(String, Vec<u8>)],
    Vec<(String, Vec<u8>)>,
    Option<MeshResources>,
    Option<String>,
    Option<(String, Vec<u8>)>,
    Vec<crate::project::ProjectPreset>,
    Option<(String, Vec<u8>)>,
);

fn write_package(
    objects: &[geometry::Object],
    settings: (Vec<u8>, &[(String, String)]),
    sliced: Option<Sliced>,
    metadata: PackageMetadata<'_>,
    scene: (Option<&scene::SceneLayout<'_>>, bool, bool),
) -> Result<Vec<u8>, SliceError> {
    write_package_with_members((objects, settings), sliced, metadata, scene, None)
}

pub(in crate::project::export) fn write_package_with_members(
    (objects, (settings, mesh_metadata)): PackageInput<'_>,
    mut sliced: Option<Sliced>,
    (
        loaded_metadata,
        saved_plates,
        previews,
        auxiliary,
        stored_members,
        saved_sharing,
        plate_bed_type,
        custom_member,
        project_presets,
        cut_information,
    ): PackageMetadata<'_>,
    (scene, skip_model, split_model): (Option<&scene::SceneLayout<'_>>, bool, bool),
    mut backup_members: Option<&mut BackupMembers<'_>>,
) -> Result<Vec<u8>, SliceError> {
    let sharing = sliced
        .as_mut()
        .and_then(|s| s.mesh_resources.take())
        .or(saved_sharing);
    let objects = object_entries(objects, sharing.as_ref());
    let skip_model = skip_model || sliced.as_ref().is_some_and(|sliced| sliced.skip_model);
    let svg_members = if skip_model {
        Vec::new()
    } else {
        xml::svg_members(&objects)
    };
    let plate_count = sliced.as_ref().and_then(|sliced| sliced.plate_count);
    let custom_gcodes = sliced
        .as_mut()
        .and_then(|sliced| sliced.custom_gcodes.take());
    let cover_targets = sliced
        .as_mut()
        .map(|sliced| std::mem::take(&mut sliced.cover_targets))
        .unwrap_or_default();
    let mut model_metadata = sliced
        .as_mut()
        .map(|sliced| std::mem::take(&mut sliced.model_metadata))
        .unwrap_or_default();
    model_metadata.extend(mesh_metadata.iter().cloned());
    let plate_settings = sliced
        .as_ref()
        .map_or_else(Vec::new, |sliced| sliced.plate_settings.clone());
    let sliced = sliced.map(|sliced| sliced.members);
    let sliced_output = sliced.is_some();
    let model_settings = xml::model_settings(
        &objects,
        sliced.as_deref(),
        (
            saved_plates.as_slice(),
            previews.as_ref(),
            plate_count,
            plate_bed_type.as_deref(),
            plate_settings.as_slice(),
        ),
        scene,
        skip_model,
    )
    .into_bytes();
    let mut entries = vec![(
        "[Content_Types].xml".to_owned(),
        xml::content_types().into_bytes(),
    )];
    let cover = previews.as_ref().and_then(PlateImages::cover);
    let one_plate = previews.as_ref().is_some_and(PlateImages::is_one_plate);
    if let Some(images) = previews {
        images.write(&mut entries)?;
    }
    if let Some(sliced) = &sliced {
        for member in sliced {
            entries.push((plate_json_name(member.plate), member.plate_json.clone()));
        }
    }
    // bbs_3mf.cpp:7404,7437,7465: SkipModel writes no object resources, build items, object
    // files or their relationships.
    let model_objects = if skip_model { &[][..] } else { &objects[..] };
    entries.push((
        MODEL.to_owned(),
        xml::main_model(
            model_objects,
            loaded_metadata,
            &cover_targets,
            &model_metadata,
            split_model,
        )
        .into_bytes(),
    ));
    if !skip_model && split_model {
        entries.push((
            "3D/_rels/3dmodel.model.rels".to_owned(),
            xml::relationships(objects.iter().map(|object| object.path.as_str())).into_bytes(),
        ));
    }
    if split_model {
        if let Some(members) = backup_members.as_mut() {
            backup::collect_backup_members(model_objects, &model_metadata, members);
        } else {
            entries.extend(model_objects.iter().map(|object| {
                (
                    object.path.clone(),
                    xml::mesh_model(object, &model_metadata).into_bytes(),
                )
            }));
        }
    }
    if let Some(custom_gcodes) = custom_gcodes {
        entries.push(("Metadata/custom_gcode_per_layer.xml".into(), custom_gcodes));
    }
    // bbs_3mf.cpp:6690,6711,6716: stored layer-height profiles, layer config ranges and brim ear
    // points precede the project settings.
    entries.extend(stored_members);
    entries.extend(custom_member);
    // bbs_3mf.cpp:6749: the custom G-codes go in before the project settings.
    entries.extend(scene.and_then(scene::SceneLayout::custom_gcodes));
    entries.push((SETTINGS.to_owned(), settings));
    let mut preset_counts = [0usize; 3];
    for preset in project_presets {
        let (prefix, slot) = match preset.kind {
            crate::project::ProjectPresetKind::Print => ("process_settings", &mut preset_counts[0]),
            crate::project::ProjectPresetKind::Filament => {
                ("filament_settings", &mut preset_counts[1])
            }
            crate::project::ProjectPresetKind::Printer => {
                ("machine_settings", &mut preset_counts[2])
            }
        };
        *slot += 1;
        entries.push((format!("Metadata/{prefix}_{slot}.config"), preset.bytes));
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
        let mut statistics = Vec::new();
        for member in sliced {
            let path = plate_gcode_name(member.plate);
            paths.push(path.clone());
            entries.push((path, member.gcode));
            if let Some(json) = member.statistics {
                statistics.push((plate_statistics_name(member.plate), json));
            }
        }
        // bbs_3mf.cpp:9066-9074 writes plate statistics immediately after G-code.
        entries.extend(statistics);
        // bbs_3mf.cpp:7121-7123: _add_relationships_file_to_archive skips the rels file when targets is empty.
        if !paths.is_empty() {
            entries.push((
                "Metadata/_rels/model_settings.config.rels".to_owned(),
                xml::gcode_relationship(paths.iter().map(String::as_str)).into_bytes(),
            ));
        }
        (slice_info, filament_sequence)
    } else if let Some(scene) = scene {
        (
            xml::slice_info_header().into_bytes(),
            scene.filament_sequence(),
        )
    } else {
        let entries: Vec<String> = (1..=saved_plates.len().max(1))
            .map(|plate| {
                format!(
                    "\"plate_{plate}\":{{\"nozzle_sequence\":[],\"optimal_assignment\":[],\"sequence\":[]}}"
                )
            })
            .collect();
        (
            xml::slice_info_header().into_bytes(),
            format!("{{{}}}", entries.join(",")).into_bytes(),
        )
    };
    entries.extend(svg_members);
    entries.push(("Metadata/model_settings.config".to_owned(), model_settings));
    entries.extend(cut_information);
    entries.extend([
        ("Metadata/slice_info.config".to_owned(), slice_info),
        (
            "Metadata/filament_sequence.json".to_owned(),
            filament_sequence,
        ),
    ]);
    let relationships = xml::root_relationships(
        cover,
        loaded_metadata,
        auxiliary.iter().map(|(name, _)| name.as_str()),
        one_plate,
    );
    let auxiliary_at = entries.len();
    entries.push(("_rels/.rels".to_owned(), relationships.into_bytes()));
    if sliced_output {
        let (stream, renames) = members::write_members(
            ZipWriter::new_stream(Vec::new()),
            entries,
            auxiliary,
            auxiliary_at,
        )?;
        let mut bytes = stream.into_inner();
        zip_records::write_native_fields(&mut bytes)?;
        members::restore_duplicate_names(&mut bytes, &renames)?;
        Ok(bytes)
    } else {
        let (cursor, renames) = members::write_members(
            ZipWriter::new(Cursor::new(Vec::new())),
            entries,
            auxiliary,
            auxiliary_at,
        )?;
        let mut bytes = cursor.into_inner();
        members::restore_duplicate_names(&mut bytes, &renames)?;
        Ok(bytes)
    }
}

pub(super) fn invalid(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(reason.into())
}

fn deferred(reason: &str) -> SliceError {
    invalid(format!("unsupported 3MF export: {reason}"))
}
