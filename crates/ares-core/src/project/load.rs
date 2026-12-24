mod archive;
mod assemble;
pub(super) use archive::{import_archive, is_bbl_family_archive, read_cli_geometry};
pub(super) use io::read_optional;
mod colors;
mod graph;
mod io;
mod mesh_prepare;
mod metadata;
mod model_settings;
mod previews;
mod profile_project;
mod settings;
mod volume_metadata;
pub(crate) use profile_project::LoadedProfileProject;
pub(crate) use settings::{materialize_embedded, normalize_embedded};

use std::collections::BTreeSet;

use crate::{SliceError, profiles::RetainedConnectionFields};

use super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    domain::{Project, ProjectDocuments},
    filament_sequence::FilamentSequences,
    model_settings::ModelSettings,
    model_xml::ModelMetadata,
    plate::PlateJson,
    raw_settings::ProjectSettingsRaw,
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
    slice_info::SliceInfo,
    xml::{JsonRole, XmlRole, deserialize_xml},
};
use io::{read, read_json, read_xml};

const ROOT_RELATIONSHIPS_PATH: &str = "_rels/.rels";
const MODEL_SETTINGS_PATH: &str = "Metadata/model_settings.config";
const SLICE_INFO_PATH: &str = "Metadata/slice_info.config";
const FILAMENT_SEQUENCE_PATH: &str = "Metadata/filament_sequence.json";
const PROJECT_SETTINGS_PATH: &str = "Metadata/project_settings.config";
const LAYER_HEIGHT_PROFILE_PATH: &str = "Metadata/layer_heights_profile.txt";

/// One value the 3MF load replaced (`ConfigSubstitution`, `Config.hpp:263-267`): the option key,
/// the wire text it carried and the value it now holds, serialized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigSubstitution {
    pub key: String,
    pub old_value: String,
    pub new_value: String,
}

impl ConfigSubstitution {
    pub(crate) fn new(key: &str, old_value: &str, new_value: &str) -> Self {
        Self {
            key: key.to_owned(),
            old_value: old_value.to_owned(),
            new_value: new_value.to_owned(),
        }
    }
}

/// The substitutions the 3MF load makes in the project settings
/// (`config_substitutions` of `Model::read_from_file`, `OrcaSlicer.cpp:1737-1758`), which the CLI
/// reports after the load (`cli_report_config_substitutions`, `:1992`). `load_from_json` hands
/// each value to `handle_legacy` before `set_deserialize_raw` substitutes it (`set_deserialize_nothrow`, `Config.cpp:596-611`), so
/// a legacy token (`enable_arc_fitting` "0") is translated, not substituted.
pub fn project_config_substitutions(
    input: impl AsRef<[u8]>,
) -> Result<Vec<ConfigSubstitution>, SliceError> {
    let mut archive = ProjectArchive::open(input.as_ref(), ArchiveLimits::PROJECT)?;
    let (mut raw, mut substitutions) = read_project_settings(&mut archive)?.unwrap_or_default();
    settings::normalize_embedded(&mut raw, &mut substitutions);
    Ok(substitutions)
}

pub fn load_project(input: impl AsRef<[u8]>) -> Result<Project, SliceError> {
    load_project_with(input, &crate::ConfigOverrides::default())
}

/// `load_project` with user option overrides applied on the
/// project-settings layer (`ConfigBase::apply_only`, `Config.cpp:461`:
/// last write wins). See `crate::ConfigOverrides` (M854).
pub fn load_project_with(
    input: impl AsRef<[u8]>,
    overrides: &crate::ConfigOverrides,
) -> Result<Project, SliceError> {
    load_project_with_preparation(input, overrides).map(|(project, _)| project)
}

pub(crate) fn load_project_with_preparation(
    input: impl AsRef<[u8]>,
    overrides: &crate::ConfigOverrides,
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let bytes = input.as_ref();
    if crate::InputFormat::detect(bytes) == crate::InputFormat::Step {
        let meshes = crate::step::load_step_meshes(bytes, crate::CadImportOptions::default())?;
        let (volumes, ground_z) = crate::cad::build_cad_volumes("input.step", meshes)?;
        return Project::from_cad_with_slice_options(
            "input.step",
            volumes,
            ground_z,
            &crate::SliceOptions::default(),
            overrides,
        );
    }
    let loaded = load_project_raw(
        bytes,
        overrides,
        Some(RetainedConnectionFields::Reset),
        (false, false),
        "",
    )?;
    Ok((loaded.project, loaded.preparation))
}

pub(crate) fn load_project_for_profiles(
    input: &[u8],
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let loaded = load_project_raw(
        input,
        &crate::ConfigOverrides::default(),
        None,
        (false, false),
        "",
    )?;
    Ok((loaded.project, loaded.preparation))
}

fn load_project_raw(
    input: &[u8],
    overrides: &crate::ConfigOverrides,
    retained_defaults: Option<RetainedConnectionFields>,
    cli_flags: (bool, bool),
    filename: &str,
) -> Result<profile_project::LoadedProjectData, SliceError> {
    let (cli_import, _) = cli_flags;
    let mut archive = if input.is_empty() {
        Err(SliceError::EmptyInput)
    } else {
        ProjectArchive::open(input, ArchiveLimits::PROJECT)
    }
    .map_err(|error| import_error(error, cli_import))?;
    load_project_from_archive(
        &mut archive,
        overrides,
        retained_defaults,
        cli_flags,
        filename,
    )
}

fn import_error(error: SliceError, cli_import: bool) -> SliceError {
    if cli_import {
        SliceError::model_read(error)
    } else {
        error
    }
}

fn load_project_from_archive(
    archive: &mut ProjectArchive<'_>,
    overrides: &crate::ConfigOverrides,
    retained_defaults: Option<RetainedConnectionFields>,
    (capture_cli_metadata, check_version): (bool, bool),
    filename: &str,
) -> Result<profile_project::LoadedProjectData, SliceError> {
    let (prefetched_rels, prefetched_root) = if check_version {
        profile_project::prefetch_and_check_version(archive)?
    } else {
        (None, None)
    };
    let archive_paths = archive.paths().cloned().collect::<BTreeSet<_>>();
    let has_painted_layer_height_profile = archive_paths.iter().any(|path| {
        path.as_str()
            .eq_ignore_ascii_case(LAYER_HEIGHT_PROFILE_PATH)
    });
    let model_read = |error| import_error(error, capture_cli_metadata);
    let root_relationships: Relationships = match prefetched_rels {
        Some(bytes) => deserialize_xml(&bytes, XmlRole::Relationships),
        None => read_xml(archive, ROOT_RELATIONSHIPS_PATH, XmlRole::Relationships),
    }
    .map_err(model_read)?;
    let root_model = root_relationships
        .resolve_required(&PackagePath::root(), MODEL_RELATIONSHIP_TYPE)
        .map_err(model_read)?;
    previews::validate_root_previews(&root_relationships)?;

    let graph = graph::load(
        archive,
        &archive_paths,
        root_model,
        &root_relationships,
        prefetched_root,
    )
    .map_err(model_read)?;

    let mut model_settings = model_settings::load(archive)?.unwrap_or_default();
    previews::validate_plate_previews(&model_settings)?;
    let slice_info: SliceInfo = read_optional(archive, SLICE_INFO_PATH)?
        .map(|bytes| deserialize_xml(&bytes, XmlRole::SliceInfo))
        .transpose()?
        .unwrap_or_default();
    let mut metadata = metadata::index(&model_settings)?;
    let filament_sequences = read_optional(archive, FILAMENT_SEQUENCE_PATH)?
        .map(|bytes| {
            FilamentSequences::read(&bytes, metadata.plates.iter().map(|plate| plate.id()))
        })
        .transpose()?
        .unwrap_or_default();

    let mut plate_documents = Vec::with_capacity(metadata.plates.len());
    for plate in &metadata.plates {
        let path = format!("Metadata/plate_{}.json", plate.id());
        // OrcaSlicer only writes plate documents when saving a sliced plate;
        // CLI exports of unsliced projects omit them.
        if archive_paths.contains(&PackagePath::root().resolve(&path)?) {
            let document: PlateJson = read_json(archive, &path, JsonRole::Plate)?;
            metadata::validate_plate_document(&document)?;
            plate_documents.push(document);
        }
    }
    let embedded = read_project_settings(archive)?;
    let project_settings_present = embedded.is_some();
    let (mut project_settings_raw, mut substitutions) = embedded.unwrap_or_default();
    // bbs_3mf.cpp:4160-4187: a parsed root OrcaSlicer tag sets the same bit as
    // a BBL Application prefix, independently of version admission.
    let root_is_bbl_family = is_bbl_family_metadata(&graph.root().document.metadata);
    let saved_bed_raw = project_settings_raw.clone();
    // OrcaSlicer.cpp:1822-1899 runs only inside the CLI `run()` BBL-3MF load;
    // GUI/browser loads and plain 3MFs keep their raw keys unchanged.
    if capture_cli_metadata && root_is_bbl_family {
        project_settings_raw.seed_cli_project_config_defaults()?;
    }
    let embedded_raw =
        (capture_cli_metadata && project_settings_present).then(|| project_settings_raw.clone());
    let upward_source = if !capture_cli_metadata || !root_is_bbl_family || !project_settings_present
    {
        Ok(None)
    } else {
        super::UpwardMachineSource::from_raw_settings(&project_settings_raw)
            .map(Some)
            .map_err(|error| error.to_string())
    };
    settings::normalize_embedded(&mut project_settings_raw, &mut substitutions);
    // Config.cpp:1151–1171 reaches the composite conversions only on success.
    if !project_settings_raw.load_interrupted() {
        project_settings_raw.normalize_filament_values_to_variants();
        project_settings_raw
            .normalize_loaded_composites()
            .map_err(SliceError::InvalidInput)?;
    }
    // Capture the embedded gate verdict before `resolve` merges overrides
    // into the raw settings (`OrcaSlicer.cpp:1800-1809` vs `:4168`).
    let embedded_post_process_nonempty =
        crate::project_slice::embedded_post_process_nonempty(&project_settings_raw);
    // Capture the embedded printer compatibility verdict on the unmerged raw
    // settings (`OrcaSlicer.cpp:1820-1895,2955-2967` vs `:4168`).
    let embedded_process_compatible =
        crate::project_slice::compatibility::reject_incompatible_process(&project_settings_raw)
            .is_ok();
    // CLI:1704 captures the old configuration before user edits.
    let preparation = crate::options::flush_matrix::PreparationContext::capture(
        &project_settings_raw,
        overrides,
    )?;
    let sparse_settings = if capture_cli_metadata {
        project_settings_raw.clone()
    } else {
        ProjectSettingsRaw::default()
    };
    let bbl_family_3mf = root_is_bbl_family;
    let saved_filament_limit =
        bbl_family_3mf.then(|| settings::saved_filament_limit(&project_settings_raw));
    let (project_settings_raw, settings) =
        settings::resolve(project_settings_raw, overrides, retained_defaults)?;

    let (mut models, mut objects) =
        assemble::project_domain(&graph, &metadata, &model_settings, saved_filament_limit)?;
    super::domain::materialize_meshes(&mut objects);
    super::domain::normalize_volume_offsets(&mut objects);
    let unsupported_cut_information =
        super::cut_information::load(archive, &archive_paths, &mut objects)?;
    super::layer_config_ranges::load(archive, &archive_paths, &mut objects)?;
    super::layer_height_profiles::load(archive, &archive_paths, &mut objects)?;
    super::brim_ear_points::load(archive, &archive_paths, &mut objects)?;
    let plates_custom_gcodes = super::plate_custom_gcodes::load(archive, &archive_paths)?;
    let published = graph
        .root()
        .document
        .metadata
        .iter()
        .any(|entry| entry.name == "orca_published" && entry.value == "1");
    if !filename.is_empty() && !root_is_bbl_family && !published {
        let build_object_ids: Vec<u32> = graph
            .root()
            .document
            .build
            .items
            .iter()
            .map(|item| item.object_id)
            .collect();
        let xml_names = graph
            .models
            .iter()
            .flat_map(|model| &model.document.resources.objects)
            .map(|object| (object.id, object.name.clone()))
            .collect();
        if super::domain::split_objects(
            &mut models,
            &mut objects,
            filename,
            &build_object_ids,
            &xml_names,
            Some(&mut model_settings),
        ) > 0
        {
            metadata = metadata::index(&model_settings)?;
        }
    }
    // bbs_3mf.cpp:1539-1551: OrcaSlicer metadata takes precedence over Application.
    let preset_file_version = graph
        .models
        .iter()
        .flat_map(|model| &model.document.metadata)
        .rfind(|entry| entry.name == "OrcaSlicer")
        .and_then(|entry| super::preset_version::parse(&entry.value))
        .or_else(|| {
            graph
                .models
                .iter()
                .flat_map(|model| &model.document.metadata)
                .rev()
                .filter(|entry| entry.name == "Application")
                .find_map(|entry| {
                    entry
                        .value
                        .strip_prefix("OrcaSlicer-")
                        .or_else(|| entry.value.strip_prefix("BambuStudio-"))
                })
                .and_then(super::preset_version::parse)
        });
    let mut project = Project::new(
        models,
        objects,
        metadata.plates,
        settings,
        ProjectDocuments {
            project_settings_raw,
            embedded_post_process_nonempty,
            embedded_process_compatible,
            config_substitutions: substitutions,
            model_settings,
            slice_info,
            filament_sequences,
            plate_documents,
            has_painted_layer_height_profile,
            bbl_family_3mf,
            preset_file_version,
            model_metadata: graph.model_info(&root_relationships),
            preset_selection: None,
            config_composer: crate::project::domain::ConfigComposer::CliRun,
        },
    );
    project.apply_legacy_bbl_wrapping_disable();
    project.cli_saved_bed = project.capture_cli_refresh_bed(Some(&saved_bed_raw));
    project.plates_custom_gcodes = plates_custom_gcodes;
    project.unsupported_cut_information = unsupported_cut_information;
    Ok(profile_project::LoadedProjectData {
        project,
        preparation,
        sparse_settings,
        embedded_raw,
        upward_source,
    })
}

/// Whether any root metadata entry marks the document as bbl-family:
/// an `Application` value prefixed `BambuStudio-`/`OrcaSlicer-`, or a
/// parseable `OrcaSlicer` version tag (`bbs_3mf.cpp:4167-4188`).
pub(crate) fn is_bbl_family_metadata(entries: &[ModelMetadata]) -> bool {
    entries.iter().any(|entry| {
        (entry.name == "Application"
            && (entry.value.starts_with("BambuStudio-") || entry.value.starts_with("OrcaSlicer-")))
            || (entry.name == "OrcaSlicer" && super::preset_version::parse(&entry.value).is_some())
    })
}

fn read_project_settings(
    archive: &mut ProjectArchive<'_>,
) -> Result<Option<(ProjectSettingsRaw, Vec<ConfigSubstitution>)>, SliceError> {
    // bbs_3mf.cpp:2806-2810: a failed `load_from_json` records the error
    // and returns; the caller at :2042-2044 continues with the config as
    // it stands (empty here, completed from defaults downstream at
    // OrcaSlicer.cpp:4255-4256). The recorded error is only logged
    // upstream (`log_errors`, bbs_3mf.cpp:9579); it never fails the load.
    Ok(read_optional(archive, PROJECT_SETTINGS_PATH)?.map(|bytes| {
        match ProjectSettingsRaw::from_embedded_json(&bytes) {
            Ok(loaded) => loaded,
            Err(error) => {
                let reason = if bytes.trim_ascii() == b"{" {
                    "[json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal".to_owned()
                } else {
                    format!("[json.exception.parse_error.101] parse error: {error}")
                };
                let mut raw = ProjectSettingsRaw::default();
                raw.set_embedded_parse_error(reason);
                (raw, Vec::new())
            }
        }
    }))
}

/// Read embedded project settings for paths that use the saved-export
/// settings fallback rather than the full project loader. A missing member
/// takes the same empty-config path as `load_project_from_archive`.
pub(crate) fn read_embedded_project_settings(
    input: &[u8],
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    Ok(read_project_settings(&mut archive)?.unwrap_or_default().0)
}
