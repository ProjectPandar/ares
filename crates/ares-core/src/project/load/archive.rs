//! `Model.cpp:522–604`, `bbs_3mf.cpp:1979–2207`: archive model/config loading.

use super::{
    ArchiveLimits, MODEL_RELATIONSHIP_TYPE, ModelSettings, PackagePath, Project, ProjectArchive,
    ProjectDocuments, ProjectSettingsRaw, ROOT_RELATIONSHIPS_PATH, Relationships, XmlRole,
    assemble, graph, metadata, read_located, read_xml, settings,
};
use crate::project::{
    domain::ConfigComposer,
    filament_sequence::FilamentSequences,
    import::{ArchiveIdentity, ThreeMfImport, ThreeMfImportDecision, ThreeMfOrigin},
    raw_settings::RawConfigValue,
};
use crate::project::{model_xml::ModelMetadata, preset_version};

mod cli_config;
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadStrategy, ProfileSliceRequest, SliceError, profiles,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::project) fn import_archive(
    input: &[u8],
    strategy: LoadStrategy,
    request: ProfileSliceRequest<'_>,
) -> Result<ThreeMfImport, SliceError> {
    let mut imported = read_archive(input, strategy, request.filename, Some(request))?;
    imported.model.seed_missing_part_sources(request.filename);
    Ok(imported)
}

pub(in crate::project) fn read_cli_geometry(
    input: &[u8],
    filename: &str,
    first: bool,
    selection: Option<u32>,
) -> Result<Project, SliceError> {
    // OrcaSlicer.cpp:1742–1759 loads config only for a 3MF in the first position.
    let mut strategy = LoadStrategy::LOAD_MODEL | LoadStrategy::ADD_DEFAULT_INSTANCES;
    if first {
        strategy = strategy | LoadStrategy::LOAD_CONFIG | LoadStrategy::LOAD_AUXILIARY;
    }
    let mut model = read_archive(input, strategy, filename, None)
        .map_err(|error| match error {
            SliceError::UnsupportedProjectFeature(_) | SliceError::FileListInvalidOrder => error,
            _ => SliceError::model_read(error),
        })?
        .model;
    if model.has_plate_records
        && let Some(plate) = selection.filter(|&plate| plate > 0)
    {
        model.prepare_import_scope(Some(plate));
    }
    if model.objects().is_empty() {
        return Err(SliceError::EmptySelectedPlate);
    }
    model.add_default_instances();
    model.ensure_import_objects_on_bed();
    Ok(model)
}

pub(in crate::project) fn is_bbl_family_archive(input: &[u8]) -> Result<bool, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let identity = crate::project::model_identity::ModelIdentity::read(&mut archive)?;
    Ok(is_bbl_family_metadata(identity.metadata()))
}

fn read_archive(
    input: &[u8],
    strategy: LoadStrategy,
    filename: &str,
    request: Option<ProfileSliceRequest<'_>>,
) -> Result<ThreeMfImport, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let paths = archive.paths().cloned().collect::<BTreeSet<_>>();
    let relationships: Relationships = read_xml(
        &mut archive,
        ROOT_RELATIONSHIPS_PATH,
        XmlRole::Relationships,
    )?;
    let root = relationships.resolve_required(&PackagePath::root(), MODEL_RELATIONSHIP_TYPE)?;
    let graph = graph::load(&mut archive, root, &relationships, None).map_err(|error| {
        if matches!(error, SliceError::EmptyInput) {
            error
        } else {
            model_failure()
        }
    })?;
    let (published, published_substitutions) =
        crate::project::load::parse_published_metadata_with_substitutions(
            &graph.root().document.metadata,
        );
    let published_loaded = request.is_some()
        && published
            .as_ref()
            .is_some_and(|config| config.published && !config.config.is_empty());
    if request.is_none()
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
        && is_bbl_family_metadata(&graph.root().document.metadata)
    {
        return Err(SliceError::UnsupportedProjectFeature(
            "saved 3MF among positional inputs".into(),
        ));
    }
    // `Model::read_from_file` (CLI, `Model.cpp:470-476`) loads every `.3mf`
    // through `load_bbs_3mf`; only `Model::read_from_archive` (`Model.cpp:535`)
    // runs `PrusaFileParser`.
    let detector = request.is_some()
        && archive
            .locate_relationship(&PackagePath::entry(b"3D/_rels/3dmodel.model.rels"))
            .is_none();
    let identity = ArchiveIdentity::from_metadata(&graph.root().document.metadata, detector);
    let slice_plates = if strategy.contains(LoadStrategy::LOAD_CONFIG)
        && identity.origin != ThreeMfOrigin::Prusa
    {
        super::slice_info::parse(&mut archive)
    } else {
        Vec::new()
    };
    if identity.origin == ThreeMfOrigin::Prusa && identity.format_version > 1 {
        return Err(SliceError::InvalidInput("The selected 3mf file has been saved with a newer version of OrcaSlicer and is not compatible.".to_owned()));
    }
    let project_presets = if identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
        && !published_loaded
    {
        let generator_version = super::embedded_presets::generator_version(&graph);
        super::embedded_presets::load(&mut archive, generator_version.as_deref())?
    } else {
        Vec::new()
    };
    let (mut loaded_raw, mut config_substitutions) = if identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
    {
        cli_config::global_config(&mut archive)?
    } else {
        Default::default()
    };
    if published_loaded && let Some(published) = published.as_ref() {
        loaded_raw.extend(published.config.as_map().clone());
    }
    config_substitutions.extend(published_substitutions);
    let config_loaded = loaded_raw
        .iter()
        .map(|entry| entry.map(|(key, value)| value.map(|value| (key.to_owned(), value))))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SliceError::InvalidInput)?
        .into_iter()
        .flatten()
        .collect::<BTreeMap<_, _>>();
    let mut info = identity.info(strategy, config_loaded);
    let root_is_bbl_family = is_bbl_family_metadata(&graph.root().document.metadata);
    let mut model_settings = if identity.origin != ThreeMfOrigin::Prusa {
        match super::model_settings::load(&mut archive) {
            Ok(settings) => settings.unwrap_or_default(),
            Err(error) if root_is_bbl_family => return Err(error),
            Err(_) => ModelSettings::default(),
        }
    } else {
        ModelSettings::default()
    };
    let metadata = metadata::index(&model_settings)?;
    let saved_plate_count = metadata.plates.len() as u32;
    let (models, mut objects) = if identity.origin == ThreeMfOrigin::Prusa {
        assemble::prusa_domain(
            &graph,
            &mut archive,
            &paths,
            filename,
            identity.format_version,
        )?
    } else if strategy.contains(LoadStrategy::LOAD_MODEL) {
        let (models, mut objects) = assemble::project_domain(
            &graph,
            &metadata,
            &model_settings,
            (
                settings::saved_filament_limit(&loaded_raw),
                filename,
                matches!(identity.origin, ThreeMfOrigin::Bambu | ThreeMfOrigin::Orca),
            ),
            &mut config_substitutions,
        )?;
        assemble::record_split_copies(&objects, &mut model_settings);
        crate::project::domain::finish_bambu_import(
            &mut objects,
            loaded_raw
                .get("filament_ids")
                .map_or(i32::MAX, |value| value.len() as i32),
        );
        (models, objects)
    } else {
        (Vec::new(), Vec::new())
    };
    if identity.origin != ThreeMfOrigin::Prusa {
        super::seed_part_sources(&mut objects, filename);
        crate::project::domain::materialize_meshes(&mut objects);
        crate::project::domain::normalize_volume_offsets(&mut objects);
    }
    if identity.origin == ThreeMfOrigin::Prusa && objects.is_empty() {
        return Err(model_failure());
    }
    if identity.origin != ThreeMfOrigin::Prusa && strategy.contains(LoadStrategy::LOAD_MODEL) {
        crate::project::cut_information::load(&mut archive, &mut objects)?;
    }
    crate::project::layer_config_ranges::load(
        &mut archive,
        &mut objects,
        &mut config_substitutions,
    )?;
    crate::project::layer_height_profiles::load(&mut archive, &mut objects)?;
    crate::project::brim_ear_points::load(&mut archive, &mut objects)?;
    let Some(request) = request else {
        ConfigSubstitution::sort_remove_duplicates(&mut config_substitutions);
        info.config_substitutions = config_substitutions.clone();
        let mut model = Project::from_stl_objects(filename, objects);
        if strategy.contains(LoadStrategy::LOAD_CONFIG) {
            cli_config::attach_cli_config(
                &mut model,
                loaded_raw,
                project_presets,
                config_substitutions,
            );
        } else {
            model.documents_mut().config_substitutions = config_substitutions;
        }
        model.has_plate_records = !metadata.plates.is_empty();
        model.documents_mut().slice_plates = slice_plates;
        if !metadata.plates.is_empty() {
            model.replace_plates(metadata.plates);
            model.set_plate_settings(model_settings.plates);
        }
        model.set_cli_loaded_cursor(saved_plate_count);
        return Ok(ThreeMfImport {
            model,
            info,
            auxiliary: Vec::new(),
            published,
        });
    };
    let mut raw = if published_loaded {
        current_config(input, request)?
    } else {
        match info.effective_strategy {
            // Plater.cpp:9463–9465: apply the sparse project config over FullPrintConfig defaults.
            ThreeMfImportDecision::Project => {
                let mut raw = loaded_raw;
                config_substitutions.extend(profiles::number_filament_columns(
                    &mut raw,
                    request.catalog_json,
                    &project_presets,
                )?);
                if profiles::entry::uses_project_selection(request.selection_json)? {
                    // Plain project slices do not run the plater's preset selection.
                    profiles::apply_retained_preset_defaults(&mut raw, None, (false, false))?;
                }
                raw
            }
            ThreeMfImportDecision::Geometry => current_config(input, request)?,
        }
    };
    ConfigSubstitution::sort_remove_duplicates(&mut config_substitutions);
    info.config_substitutions = config_substitutions.clone();
    info.preset_warning = if info.effective_strategy == ThreeMfImportDecision::Project
        && !is_published_3mf_metadata(&graph.root().document.metadata)
        && !raw.is_empty()
    {
        let loaded = crate::profiles::loaded_catalog(request.catalog_json)?;
        crate::profiles::validate_project_presets(&raw, &loaded.catalog)?
    } else {
        None
    };
    // Capture the embedded gate verdict before overrides merge into the
    // raw settings (`OrcaSlicer.cpp:1800-1809` vs `:4168`).
    let embedded_post_process_nonempty = crate::project_slice::embedded_post_process_nonempty(&raw);
    // Capture the embedded printer compatibility verdict on the unmerged raw
    // settings (`OrcaSlicer.cpp:1820-1895,2955-2967` vs `:4168`).
    let embedded_process_compatible =
        crate::project_slice::compatibility::reject_incompatible_process(&raw).is_ok();
    // The request's edits belong to the current presets, which a project replaces
    // (Plater.cpp:9463-9465,9514-9515).
    let no_edits = ConfigOverrides::default();
    let overrides = match info.effective_strategy {
        ThreeMfImportDecision::Project if !published_loaded => &no_edits,
        ThreeMfImportDecision::Project | ThreeMfImportDecision::Geometry => request.overrides,
    };
    overrides.apply(&mut raw)?;
    raw.handle_legacy_after_overrides(overrides);
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    let settings =
        crate::options::json_deserialize::with_overrides::
            deserialize_preset_project_builder_with_overrides(
            raw.clone().into_object(),
            overrides,
        )
        .map_err(|error| {
            SliceError::InvalidInput(format!("imported project settings are invalid: {error}"))
        })?
        .resolve();
    let bbl_family_3mf = matches!(identity.origin, ThreeMfOrigin::Bambu | ThreeMfOrigin::Orca);
    let project_settings_raw = if published_loaded {
        super::materialize_embedded(raw.clone(), &crate::ConfigOverrides::default())?.0
    } else {
        raw
    };
    let documents = ProjectDocuments {
        model_settings,
        project_settings_raw,
        embedded_post_process_nonempty,
        embedded_process_compatible,
        config_substitutions,
        filament_sequences: match read_located(&mut archive, super::FILAMENT_SEQUENCE_PATH) {
            Some(bytes) => {
                FilamentSequences::read(&bytes, metadata.plates.iter().map(|plate| plate.id()))?
            }
            None => FilamentSequences::default(),
        },
        has_painted_layer_height_profile: paths.iter().any(|path| {
            path.as_str()
                .eq_ignore_ascii_case(super::LAYER_HEIGHT_PROFILE_PATH)
        }),
        bbl_family_3mf,
        cli_bbl_3mf: bbl_family_3mf,
        amf_inches_seen: false,
        preset_file_version: None,
        model_metadata: graph.model_info(&relationships),
        preset_selection: None,
        // Plater.cpp:9451-9622: a geometry load composes the current preset selection
        // through Composition::Gui, so its groups keep full_fff_config semantics.
        config_composer: if published_loaded {
            ConfigComposer::FullFffConfig
        } else {
            match info.effective_strategy {
                ThreeMfImportDecision::Project => ConfigComposer::CliRun,
                ThreeMfImportDecision::Geometry => ConfigComposer::FullFffConfig,
            }
        },
        project_presets,
        slice_plates,
    };
    let mut model = Project::new(models, objects, metadata.plates, settings, documents);
    model.has_plate_records = !model.plates().is_empty();
    model.set_cli_loaded_cursor(saved_plate_count);
    model.plates_custom_gcodes = crate::project::plate_custom_gcodes::load(&mut archive)?;
    Ok(ThreeMfImport {
        model,
        info,
        auxiliary: Vec::new(),
        published,
    })
}

// Plater.cpp:9451–9622: only a geometry load uses the current preset composition.
fn current_config(
    input: &[u8],
    request: ProfileSliceRequest<'_>,
) -> Result<ProjectSettingsRaw, SliceError> {
    profiles::entry::with_profile_source(input, request, profiles::Composition::Gui, |source| {
        let profile = source.profile.ok_or_else(|| {
            SliceError::InvalidInput(
                "3MF geometry import requires explicit current profile selection".to_owned(),
            )
        })?;
        let mut raw = profile.raw.clone();
        let preset = &profile.composed.settings().project.preset;
        raw.insert(
            "printer_settings_id".to_owned(),
            RawConfigValue::Text(preset.printer_settings_id.0.clone()),
        );
        raw.insert(
            "print_settings_id".to_owned(),
            RawConfigValue::Text(preset.print_settings_id.0.clone()),
        );
        raw.insert_strings("filament_settings_id", &preset.filament_settings_id.0);
        Ok(raw)
    })
}

fn model_failure() -> SliceError {
    SliceError::InvalidInput("Loading of a model file failed.".to_owned())
}

/// `bbs_3mf_is_published` (`bbs_3mf.cpp:9621-9734`): reads only the root
/// model metadata and stops at the first `orca_published` entry.
pub(crate) fn is_published_3mf_archive(input: &[u8]) -> bool {
    let Ok(mut archive) = ProjectArchive::open(input, ArchiveLimits::PROJECT) else {
        return false;
    };
    let Ok(identity) = crate::project::model_identity::ModelIdentity::read(&mut archive) else {
        return false;
    };
    identity
        .metadata()
        .find(|entry| entry.name == "orca_published")
        .is_some_and(|entry| entry.value == "1")
}

pub(crate) fn is_published_3mf_metadata(entries: &[ModelMetadata]) -> bool {
    entries
        .iter()
        .rev()
        .find(|entry| entry.name == "orca_published")
        .is_some_and(|entry| entry.value == "1")
}

/// Whether any root metadata entry marks the document as bbl-family
/// (`bbs_3mf.cpp:4167-4188`).
pub(crate) fn is_bbl_family_metadata<'a>(
    entries: impl IntoIterator<Item = &'a ModelMetadata>,
) -> bool {
    entries.into_iter().any(|entry| {
        (entry.name == "Application"
            && (entry.value.starts_with("BambuStudio-") || entry.value.starts_with("OrcaSlicer-")))
            || (entry.name == "OrcaSlicer" && preset_version::parse(&entry.value).is_some())
    })
}
