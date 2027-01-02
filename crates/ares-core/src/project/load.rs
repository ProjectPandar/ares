mod archive;
mod config_substitution;
pub use config_substitution::{ConfigSubstitution, project_config_substitutions};
mod assemble;
pub(super) use archive::{import_archive, is_bbl_family_archive, read_cli_geometry};
pub(crate) use archive::{
    is_bbl_family_metadata, is_published_3mf_archive, is_published_3mf_metadata,
};
pub(super) use io::read_optional;
pub use published::{
    PublishedConfig, PublishedExtruderLayout, PublishedMaterialEntry, PublishedOpenReport,
    parse_published_metadata_pairs, parse_published_metadata_pairs_with_substitutions,
    parse_published_metadata_with_substitutions,
};
mod colors;
mod embedded_presets;
mod graph;
mod io;
mod mesh_prepare;
mod metadata;
mod model_settings;
mod profile_project;
mod published;
mod settings;
mod slice_info;
mod volume_metadata;
pub(crate) use embedded_presets::is_member;
pub(crate) use profile_project::LoadedProfileProject;
pub(crate) use settings::{
    initialize_bbl_family_defaults, read_embedded_project_settings,
    reject_empty_crash_slicing_vectors, reject_empty_slicing_vectors, supply_wipe_tower_defaults,
};
pub(crate) use settings::{materialize_embedded, normalize_embedded};

use std::cell::RefCell;

use crate::{SliceError, profiles::RetainedConnectionFields};

use super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    domain::{Project, ProjectDocuments},
    filament_sequence::FilamentSequences,
    model_settings::ModelSettings,
    raw_settings::ProjectSettingsRaw,
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
    xml::{XmlRole, deserialize_xml},
};
use io::{read_located, read_xml};

const ROOT_RELATIONSHIPS_PATH: &str = "_rels/.rels";
const MODEL_SETTINGS_PATH: &str = "Metadata/model_settings.config";
const FILAMENT_SEQUENCE_PATH: &str = "Metadata/filament_sequence.json";
const PROJECT_SETTINGS_PATH: &str = "Metadata/project_settings.config";
const LAYER_HEIGHT_PROFILE_PATH: &str = "Metadata/layer_heights_profile.txt";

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
    load_project_with_preparation(input, overrides, "").map(|(project, _)| project)
}

thread_local! {
    static LOAD_CANCEL: RefCell<Option<crate::CancelToken>> = const { RefCell::new(None) };
}

pub(crate) fn with_load_cancel<T>(token: crate::CancelToken, work: impl FnOnce() -> T) -> T {
    let previous = LOAD_CANCEL.with(|slot| slot.replace(Some(token)));
    let result = work();
    LOAD_CANCEL.with(|slot| *slot.borrow_mut() = previous);
    result
}

pub(crate) fn load_canceled() -> bool {
    LOAD_CANCEL.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(crate::CancelToken::is_canceled)
    })
}

pub(crate) fn load_project_with_preparation(
    input: impl AsRef<[u8]>,
    overrides: &crate::ConfigOverrides,
    filename: &str,
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let bytes = input.as_ref();
    if crate::InputFormat::detect(bytes) == crate::InputFormat::Step {
        let meshes = crate::step::read_step(bytes, crate::CadImportOptions::default())?;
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
        filename,
    )?;
    Ok((loaded.project, loaded.preparation))
}

pub(crate) fn load_project_for_profiles(
    input: &[u8],
    filename: &str,
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let loaded = load_project_raw(
        input,
        &crate::ConfigOverrides::default(),
        None,
        (false, false),
        filename,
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
        profile_project::prefetch_root(archive)?
    } else {
        (None, None)
    };
    let has_painted_layer_height_profile = archive.visible_entries().any(|(_, path)| {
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

    let graph = match graph::load(archive, root_model, &root_relationships, prefetched_root) {
        Ok(graph) => graph,
        Err(error) => {
            if load_canceled() {
                return Err(SliceError::Canceled);
            }
            return Err(model_read(error));
        }
    };

    let generator_version = embedded_presets::generator_version(&graph);
    let project_presets = embedded_presets::load(archive, generator_version.as_deref())?;
    let root_is_bbl_family = is_bbl_family_metadata(&graph.root().document.metadata);
    let mut model_settings = match model_settings::load(archive) {
        Ok(settings) => settings.unwrap_or_default(),
        Err(_) if !root_is_bbl_family => ModelSettings::default(),
        Err(error) => return Err(model_read(error)),
    };
    let metadata = metadata::index(&model_settings)?;
    let saved_plate_count = metadata.plates.len() as u32;
    let filament_sequences = read_located(archive, FILAMENT_SEQUENCE_PATH)
        .map(|bytes| {
            FilamentSequences::read(&bytes, metadata.plates.iter().map(|plate| plate.id()))
        })
        .transpose()?
        .unwrap_or_default();

    // bbs_3mf.cpp:4160-4187: a parsed root OrcaSlicer tag sets the same bit as
    // a BBL Application prefix, independently of version admission.
    let embedded = settings::read_project_settings(archive)?;
    let project_settings_present = embedded.is_some();
    let (mut project_settings_raw, mut substitutions) = embedded.unwrap_or_default();
    let embedded_config_nonempty = !project_settings_raw.as_map().is_empty();
    // OrcaSlicer.cpp:1822-1899 runs only inside the CLI `run()` BBL-3MF load;
    // GUI/browser loads and plain 3MFs keep their raw keys unchanged.
    if capture_cli_metadata && root_is_bbl_family {
        project_settings_raw.seed_cli_project_config_defaults()?;
    } else if root_is_bbl_family && retained_defaults.is_none() {
        settings::initialize_bbl_family_defaults(&mut project_settings_raw);
    }
    let mut embedded_raw =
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
    // OrcaSlicer.cpp:1804-1808,1899 create the missing definition defaults in the
    // loaded config; the keys then count as project-present for preset refresh.
    if root_is_bbl_family {
        for key in [
            "printer_model",
            "printer_extruder_variant",
            "print_extruder_variant",
            "printable_area",
        ] {
            if project_settings_raw.contains_key(key) {
                continue;
            }
            let definition = crate::option_definition(key).expect("registered definition default");
            let default = crate::options::json_deserialize::decode(
                definition.kind,
                definition.default_wire_value,
            )
            .map_err(SliceError::InvalidInput)?;
            project_settings_raw.insert(key.to_owned(), default.clone());
            if let Some(raw) = embedded_raw.as_mut() {
                raw.insert(key.to_owned(), default);
            }
        }
    }
    // OrcaSlicer.cpp:1899-1910 captures the saved bed from the post-load
    // config after Config.cpp:905-990 / handle_legacy truncation.
    let saved_bed_raw = project_settings_raw.clone();
    // Config.cpp:1151–1171 runs the composite conversion after loading;
    // an invalid thumbnail string keeps the raw parsed value on the project path.
    if !project_settings_raw.load_interrupted() {
        project_settings_raw.normalize_filament_values_to_variants();
        project_settings_raw.normalize_loaded_composites();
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
        root_is_bbl_family,
    )?;
    let sparse_settings = if capture_cli_metadata {
        project_settings_raw.clone()
    } else {
        ProjectSettingsRaw::default()
    };
    let bbl_family_3mf = root_is_bbl_family;
    let filament_limit = settings::saved_filament_limit(&project_settings_raw);
    let (project_settings_raw, settings) =
        settings::resolve(project_settings_raw, overrides, retained_defaults)?;

    if load_canceled() {
        return Err(SliceError::Canceled);
    }
    let (models, mut objects) = assemble::project_domain(
        &graph,
        &metadata,
        &model_settings,
        (filament_limit, filename, bbl_family_3mf),
        &mut substitutions,
    )?;
    assemble::record_split_copies(&objects, &mut model_settings);
    seed_part_sources(&mut objects, filename);
    super::domain::materialize_meshes(&mut objects);
    super::domain::normalize_volume_offsets(&mut objects);
    super::cut_information::load(archive, &mut objects)?;
    super::layer_config_ranges::load(archive, &mut objects, &mut substitutions)?;
    ConfigSubstitution::sort_remove_duplicates(&mut substitutions);
    super::layer_height_profiles::load(archive, &mut objects)?;
    super::brim_ear_points::load(archive, &mut objects).map_err(model_read)?;
    let plates_custom_gcodes = super::plate_custom_gcodes::load(archive)?;
    if check_version {
        super::preset_version::check_root_model_metadata(&graph.root().document.metadata)?;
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
    let has_plate_records = !metadata.plates.is_empty();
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
            filament_sequences,
            has_painted_layer_height_profile,
            bbl_family_3mf,
            cli_bbl_3mf: bbl_family_3mf,
            amf_inches_seen: false,
            preset_file_version,
            model_metadata: graph.model_info(&root_relationships),
            preset_selection: None,
            config_composer: crate::project::domain::ConfigComposer::CliRun,
            project_presets,
            slice_plates: super::load::slice_info::parse(&mut *archive),
        },
    );
    project.embedded_config_nonempty = embedded_config_nonempty;
    project.has_plate_records = has_plate_records;
    project.set_cli_loaded_cursor(saved_plate_count);
    project.apply_legacy_bbl_wrapping_disable();
    project.cli_saved_bed = project.capture_cli_refresh_bed(&saved_bed_raw);
    project.plates_custom_gcodes = plates_custom_gcodes;
    // Native seeds these fields for every archive (`bbs_3mf.cpp:2361-2375`), but the plain
    // route fills them itself in `build_plain_load`, so leave `model_settings.config`-less
    // non-BBL files alone. A plater session seeds them after its load.
    if !filename.is_empty()
        && (root_is_bbl_family
            || !archive
                .matching_entries("Metadata/model_settings.config")
                .is_empty())
    {
        project.seed_missing_part_sources(filename);
    }
    Ok(profile_project::LoadedProjectData {
        project,
        preparation,
        sparse_settings,
        embedded_raw,
        upward_source,
    })
}

pub(super) fn seed_part_sources(objects: &mut [crate::project::ProjectObject], filename: &str) {
    if filename.is_empty() {
        return;
    }
    for (object_index, object) in objects.iter_mut().enumerate() {
        for (volume_index, volume) in object.volumes_mut().iter_mut().enumerate() {
            let is_model_part =
                volume.volume_type() == crate::project::ProjectVolumeType::ModelPart;
            let source = &mut volume.source_provenance;
            if !source.input_file.is_empty() || !is_model_part {
                continue;
            }
            source.input_file = filename.to_owned();
            if source.object_index == -1 {
                source.object_index = object_index as i32;
            }
            if source.volume_index == -1 {
                source.volume_index = volume_index as i32;
            }
        }
    }
}
