//! `Model.cpp:522–604`, `bbs_3mf.cpp:1979–2207`: archive model/config loading.

use super::{
    ArchiveLimits, MODEL_RELATIONSHIP_TYPE, ModelSettings, PROJECT_SETTINGS_PATH, PackagePath,
    Project, ProjectArchive, ProjectDocuments, ProjectSettingsRaw, ROOT_RELATIONSHIPS_PATH,
    Relationships, XmlRole, assemble, graph, metadata, read, read_xml, settings,
};
use crate::project::{
    domain::ConfigComposer,
    filament_sequence::FilamentSequences,
    import::{ArchiveIdentity, ThreeMfImport, ThreeMfImportDecision, ThreeMfOrigin},
    raw_settings::RawConfigValue,
    slice_info::{SliceInfo, SliceInfoHeader},
};
use crate::project::{model_xml::ModelMetadata, preset_version};

mod split_plate;
use crate::{ConfigSubstitution, LoadStrategy, ProfileSliceRequest, SliceError, profiles};
pub(super) use split_plate::add_split_plate_instances;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::project) fn import_archive(
    input: &[u8],
    strategy: LoadStrategy,
    request: ProfileSliceRequest<'_>,
) -> Result<ThreeMfImport, SliceError> {
    read_archive(input, strategy, request.filename, Some(request))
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
            SliceError::UnsupportedProjectFeature(_) => error,
            _ => SliceError::model_read(error),
        })?
        .model;
    if let Some(metadata) = selection
        .filter(|&plate| plate > 0)
        .filter(|&plate| plate as usize <= model.plates().len())
        .and_then(|plate| {
            model
                .plates()
                .iter()
                .find(|metadata| metadata.id() == plate)
        })
    {
        let on_plate: BTreeSet<u32> = metadata
            .instances()
            .iter()
            .map(|instance| instance[0])
            .collect();
        for index in (0..model.objects().len()).rev() {
            let object = &model.objects()[index];
            if !on_plate.contains(&object.id()) || object.volumes().is_empty() {
                model.delete_object(index);
            }
        }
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
    let graph = graph::load(&mut archive, &paths, root, &relationships, None)
        .map_err(|_| model_failure())?;
    if request.is_none() && is_bbl_family_metadata(&graph.root().document.metadata) {
        return Err(if strategy.contains(LoadStrategy::LOAD_CONFIG) {
            SliceError::UnsupportedProjectFeature("saved 3MF among positional inputs".into())
        } else {
            SliceError::FileListInvalidOrder
        });
    }
    let detector = !paths.contains(&PackagePath::entry(b"3D/_rels/3dmodel.model.rels")?);
    let identity = ArchiveIdentity::from_metadata(&graph.root().document.metadata, detector);
    if identity.origin == ThreeMfOrigin::Prusa && identity.format_version > 1 {
        return Err(SliceError::InvalidInput("The selected 3mf file has been saved with a newer version of OrcaSlicer and is not compatible.".to_owned()));
    }
    let project_presets = if identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
    {
        let generator_version = super::embedded_presets::generator_version(&graph);
        super::embedded_presets::load(&mut archive, &paths, generator_version.as_deref())?
    } else {
        Vec::new()
    };
    let (loaded_raw, config_substitutions) = if identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
    {
        global_config(&mut archive, &paths)?
    } else {
        Default::default()
    };
    let config_loaded = loaded_raw
        .iter()
        .map(|entry| entry.map(|(key, value)| value.map(|value| (key.to_owned(), value))))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SliceError::InvalidInput)?
        .into_iter()
        .flatten()
        .collect::<BTreeMap<_, _>>();
    let info = identity.info(strategy, config_loaded);
    let model_settings = if identity.origin != ThreeMfOrigin::Prusa {
        super::model_settings::load(&mut archive)?.unwrap_or_default()
    } else {
        ModelSettings::default()
    };
    let metadata = metadata::index(&model_settings)?;
    let root_metadata = &graph.root().document.metadata;
    let root_is_bbl_family = is_bbl_family_metadata(root_metadata);
    let published = is_published_3mf_metadata(root_metadata);
    let xml_names: BTreeMap<u32, String> = graph
        .root()
        .document
        .resources
        .objects
        .iter()
        .map(|object| (object.id, object.name.clone()))
        .collect();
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
        let (mut models, mut objects) = assemble::project_domain(
            &graph,
            &metadata,
            &model_settings,
            Some(settings::saved_filament_limit(&loaded_raw)),
        )?;
        crate::project::domain::finish_bambu_import(
            &mut models,
            &mut objects,
            (!root_is_bbl_family && !published).then_some((filename, &xml_names)),
            loaded_raw
                .get("filament_ids")
                .map_or(i32::MAX, |value| value.len() as i32),
        );
        (models, objects)
    } else {
        (Vec::new(), Vec::new())
    };
    if identity.origin != ThreeMfOrigin::Prusa {
        crate::project::domain::materialize_meshes(&mut objects);
        crate::project::domain::normalize_volume_offsets(&mut objects);
    }
    if identity.origin == ThreeMfOrigin::Prusa && objects.is_empty() {
        return Err(model_failure());
    }
    let unsupported_cut_information = identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_MODEL)
        && crate::project::cut_information::load(&mut archive, &paths, &mut objects)?;
    crate::project::layer_config_ranges::load(&mut archive, &paths, &mut objects)?;
    crate::project::layer_height_profiles::load(&mut archive, &paths, &mut objects)?;
    crate::project::brim_ear_points::load(&mut archive, &paths, &mut objects)?;
    let Some(request) = request else {
        let mut model = Project::from_stl_objects(filename, objects);
        if !metadata.plates.is_empty() {
            model.replace_plates(metadata.plates);
        }
        model.cli_loaded_object_id = crate::project::domain::object_id::ObjectIdCounter::cli_loaded(
            1,
            model.objects(),
            0,
            None,
        );
        model.cli_saved_plate_count = saved_plate_count;
        return Ok(ThreeMfImport { model, info });
    };
    let mut raw = match info.effective_strategy {
        // Plater.cpp:9463–9465: apply the sparse project config over FullPrintConfig defaults.
        ThreeMfImportDecision::Project => {
            let mut raw = loaded_raw;
            if profiles::entry::uses_project_selection(request.selection_json)? {
                // Plain project slices do not run the plater's preset selection.
                profiles::apply_retained_preset_defaults(&mut raw, None)?;
            }
            raw
        }
        ThreeMfImportDecision::Geometry => current_config(input, request)?,
    };
    // Capture the embedded gate verdict before overrides merge into the
    // raw settings (`OrcaSlicer.cpp:1800-1809` vs `:4168`).
    let embedded_post_process_nonempty = crate::project_slice::embedded_post_process_nonempty(&raw);
    // Capture the embedded printer compatibility verdict on the unmerged raw
    // settings (`OrcaSlicer.cpp:1820-1895,2955-2967` vs `:4168`).
    let embedded_process_compatible =
        crate::project_slice::compatibility::reject_incompatible_process(&raw).is_ok();
    request.overrides.apply(&mut raw)?;
    raw.handle_legacy_after_overrides(request.overrides);
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    let settings =
        crate::options::json_deserialize::with_overrides::
            deserialize_preset_project_builder_with_overrides(
            raw.clone().into_object(),
            request.overrides,
        )
        .map_err(|error| {
            SliceError::InvalidInput(format!("imported project settings are invalid: {error}"))
        })?
        .resolve();
    let documents = ProjectDocuments {
        model_settings,
        project_settings_raw: raw,
        embedded_post_process_nonempty,
        embedded_process_compatible,
        config_substitutions,
        slice_info: if paths.contains(&PackagePath::entry(super::SLICE_INFO_PATH.as_bytes())?) {
            read_xml(&mut archive, super::SLICE_INFO_PATH, XmlRole::SliceInfo)?
        } else {
            SliceInfo {
                header: SliceInfoHeader { items: Vec::new() },
            }
        },
        filament_sequences: if paths.contains(&PackagePath::entry(
            super::FILAMENT_SEQUENCE_PATH.as_bytes(),
        )?) {
            let bytes = read(&mut archive, super::FILAMENT_SEQUENCE_PATH)?;
            FilamentSequences::read(&bytes, metadata.plates.iter().map(|plate| plate.id()))?
        } else {
            FilamentSequences::default()
        },
        plate_documents: Vec::new(),
        has_painted_layer_height_profile: paths.iter().any(|path| {
            path.as_str()
                .eq_ignore_ascii_case(super::LAYER_HEIGHT_PROFILE_PATH)
        }),
        bbl_family_3mf: matches!(identity.origin, ThreeMfOrigin::Bambu | ThreeMfOrigin::Orca),
        preset_file_version: None,
        model_metadata: match info.effective_strategy {
            ThreeMfImportDecision::Project => graph.model_info(&relationships),
            ThreeMfImportDecision::Geometry => Default::default(),
        },
        preset_selection: None,
        config_composer: ConfigComposer::CliRun,
        project_presets,
    };
    let mut model = Project::new(models, objects, metadata.plates, settings, documents);
    model.cli_loaded_object_id =
        crate::project::domain::object_id::ObjectIdCounter::cli_loaded(1, model.objects(), 0, None);
    model.cli_saved_plate_count = saved_plate_count;
    model.unsupported_cut_information = unsupported_cut_information;
    model.plates_custom_gcodes = crate::project::plate_custom_gcodes::load(&mut archive, &paths)?;
    Ok(ThreeMfImport { model, info })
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

fn global_config(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
) -> Result<(ProjectSettingsRaw, Vec<ConfigSubstitution>), SliceError> {
    if !paths.contains(&PackagePath::entry(PROJECT_SETTINGS_PATH.as_bytes())?) {
        return Ok(Default::default());
    }
    let bytes = read(archive, PROJECT_SETTINGS_PATH)?;
    // bbs_3mf.cpp:2790–2810: malformed project JSON is nonfatal, unlike archive/XML errors.
    let Ok(mut raw) = serde_json::from_slice::<ProjectSettingsRaw>(&bytes) else {
        return Ok(Default::default());
    };
    let mut substitutions = raw
        .load_embedded_values()
        .map_err(SliceError::InvalidInput)?;
    settings::normalize_embedded(&mut raw, &mut substitutions);
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    raw.normalize_scalar_arrays()
        .map_err(SliceError::InvalidInput)?;
    // `Config.cpp:1151-1154` converts authored embedded composites at load;
    // absent options are filled from registered preset defaults later.
    if !raw.load_interrupted() {
        raw.normalize_loaded_composites();
    }
    let mut recognized = ProjectSettingsRaw::default();
    recognized.extend(
        raw.entries()
            .filter(|(key, _)| crate::options::registry::option_definition(key).is_some())
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    Ok((recognized, substitutions))
}

fn model_failure() -> SliceError {
    SliceError::InvalidInput("Loading of a model file failed.".to_owned())
}

pub(super) fn split_loaded_copies(
    graph: &graph::ModelGraph,
    models: &mut [crate::project::domain::ProjectModel],
    objects: &mut Vec<crate::project::domain::ProjectObject>,
    filename: &str,
    root_is_bbl_family: bool,
) -> Vec<(u32, u32, u32)> {
    if filename.is_empty() {
        return Vec::new();
    }
    let root_metadata = &graph.root().document.metadata;
    if root_is_bbl_family || is_published_3mf_metadata(root_metadata) {
        return Vec::new();
    }
    let xml_names: BTreeMap<u32, String> = graph
        .root()
        .document
        .resources
        .objects
        .iter()
        .map(|object| (object.id, object.name.clone()))
        .collect();
    let stem = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .strip_suffix(".3mf")
        .unwrap_or(filename);
    crate::project::domain::split_third_party_copies(models, objects, stem, &xml_names)
}

pub(crate) fn is_published_3mf_metadata(entries: &[ModelMetadata]) -> bool {
    entries
        .iter()
        .rev()
        .find(|entry| entry.name == "orca_published")
        .is_some_and(|entry| entry.value == "1")
}

/// Whether any root metadata entry marks the document as bbl-family:
/// an `Application` value prefixed `BambuStudio-`/`OrcaSlicer-`, or a
/// parseable `OrcaSlicer` version tag (`bbs_3mf.cpp:4167-4188`).
pub(crate) fn is_bbl_family_metadata<'a>(
    entries: impl IntoIterator<Item = &'a ModelMetadata>,
) -> bool {
    entries.into_iter().any(|entry| {
        (entry.name == "Application"
            && (entry.value.starts_with("BambuStudio-") || entry.value.starts_with("OrcaSlicer-")))
            || (entry.name == "OrcaSlicer" && preset_version::parse(&entry.value).is_some())
    })
}
