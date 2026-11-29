//! `Model.cpp:522–604`, `bbs_3mf.cpp:1979–2207`: archive model/config loading.

use super::{
    ArchiveLimits, CONTENT_TYPES_PATH, ContentTypes, MODEL_RELATIONSHIP_TYPE, MODEL_SETTINGS_PATH,
    ModelSettings, PROJECT_SETTINGS_PATH, PackagePath, Project, ProjectArchive, ProjectDocuments,
    ProjectSettingsRaw, ROOT_RELATIONSHIPS_PATH, Relationships, XmlRole, assemble, graph, metadata,
    read, read_xml, settings,
};
use crate::project::{
    domain::ConfigComposer,
    filament_sequence::FilamentSequences,
    import::{ArchiveIdentity, ThreeMfImport, ThreeMfImportDecision, ThreeMfOrigin},
    raw_settings::RawConfigValue,
    slice_info::{SliceInfo, SliceInfoHeader},
};
use crate::{LoadStrategy, SliceError, project_slice::ProjectSource};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::project) fn import_archive(
    source: ProjectSource<'_>,
    strategy: LoadStrategy,
    filename: &str,
) -> Result<ThreeMfImport, SliceError> {
    let ProjectSource {
        input,
        profile,
        overrides,
        ..
    } = source;
    let input = match input {
        crate::project_slice::ProjectInput::Bytes(input)
        | crate::project_slice::ProjectInput::SavedCliBytes(input) => input,
        _ => {
            return Err(SliceError::InvalidInput(
                "3MF import requires archive bytes".to_owned(),
            ));
        }
    };
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let paths = archive.paths().cloned().collect::<BTreeSet<_>>();
    let content_types: ContentTypes =
        read_xml(&mut archive, CONTENT_TYPES_PATH, XmlRole::ContentTypes)?;
    let relationships: Relationships = read_xml(
        &mut archive,
        ROOT_RELATIONSHIPS_PATH,
        XmlRole::Relationships,
    )?;
    let root = relationships.resolve_required(&PackagePath::root(), MODEL_RELATIONSHIP_TYPE)?;
    let graph = graph::load(&mut archive, &content_types, &paths, root, None)
        .map_err(|_| model_failure())?;
    let detector = !paths.contains(&PackagePath::entry(b"3D/_rels/3dmodel.model.rels")?);
    let identity = ArchiveIdentity::from_metadata(&graph.root().document.metadata, detector);
    if identity.origin == ThreeMfOrigin::Prusa && identity.format_version > 1 {
        return Err(SliceError::InvalidInput("The selected 3mf file has been saved with a newer version of OrcaSlicer and is not compatible.".to_owned()));
    }
    let loaded_raw = if identity.origin != ThreeMfOrigin::Prusa
        && strategy.contains(LoadStrategy::LOAD_CONFIG)
    {
        global_config(&mut archive, &paths)?
    } else {
        ProjectSettingsRaw::default()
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
    let model_settings = if paths.contains(&PackagePath::entry(MODEL_SETTINGS_PATH.as_bytes())?)
        && identity.origin != ThreeMfOrigin::Prusa
    {
        read_xml(&mut archive, MODEL_SETTINGS_PATH, XmlRole::ModelSettings)?
    } else {
        ModelSettings {
            objects: Vec::new(),
            plates: Vec::new(),
            assemble: None,
        }
    };
    let metadata = metadata::index(&model_settings)?;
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
            Some(settings::saved_filament_limit(&loaded_raw)),
        )?;
        crate::project::domain::finish_bambu_import(
            &mut objects,
            identity.format_version,
            |object| {
                let path = PackagePath::entry(object.source_model_path().as_bytes()).unwrap();
                graph.object(&path, object.id()).unwrap().1.name.clone()
            },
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
    crate::project::layer_config_ranges::load(&mut archive, &paths, &mut objects)?;
    crate::project::layer_height_profiles::load(&mut archive, &paths, &mut objects)?;
    crate::project::brim_ear_points::load(&mut archive, &paths, &mut objects)?;
    let mut raw = match info.effective_strategy {
        // Plater.cpp:9463–9465: apply the sparse project config over FullPrintConfig defaults.
        ThreeMfImportDecision::Project => {
            // Plater::load_files composes the sparse project settings over the
            // current full preset config before publishing the held model. This
            // matters for geometry-only slicing: a project archive may carry
            // only model-specific values (for example, layer_height), while
            // printer-owned G-code still comes from the current selection.
            let mut raw = profile.map_or_else(
                || loaded_raw.clone(),
                |profile| {
                    let mut composed = profile.raw.clone();
                    composed.extend(
                        loaded_raw
                            .entries()
                            .map(|(key, value)| (key.clone(), value.clone())),
                    );
                    composed
                },
            );
            if profile.is_none() {
                // Plain project slices do not run the plater's preset selection.
                crate::profiles::apply_retained_preset_defaults(&mut raw, None)?;
            }
            raw
        }
        ThreeMfImportDecision::Geometry => {
            let profile = profile.ok_or_else(|| {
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
            raw
        }
    };
    overrides.apply(&mut raw)?;
    raw.handle_legacy();
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    let settings = crate::options::json_deserialize::deserialize_preset_config::<
        crate::options::ProjectSettingsBuilder,
    >(raw.clone().into_object())
    .map_err(|error| {
        SliceError::InvalidInput(format!("imported project settings are invalid: {error}"))
    })?
    .resolve();
    let documents = ProjectDocuments {
        model_settings,
        project_settings_raw: raw,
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
        preset_selection: None,
        config_composer: ConfigComposer::CliRun,
    };
    let mut model = Project::new(models, objects, metadata.plates, settings, documents);
    model.plates_custom_gcodes = crate::project::plate_custom_gcodes::load(&mut archive, &paths)?;
    Ok(ThreeMfImport { model, info })
}

fn global_config(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
) -> Result<ProjectSettingsRaw, SliceError> {
    if !paths.contains(&PackagePath::entry(PROJECT_SETTINGS_PATH.as_bytes())?) {
        return Ok(ProjectSettingsRaw::default());
    }
    let bytes = read(archive, PROJECT_SETTINGS_PATH)?;
    // bbs_3mf.cpp:2790–2810: malformed project JSON is nonfatal, unlike archive/XML errors.
    let Ok(mut raw) = serde_json::from_slice::<ProjectSettingsRaw>(&bytes) else {
        return Ok(ProjectSettingsRaw::default());
    };
    raw.drop_invalid_wire_scalars();
    raw.handle_legacy();
    raw.normalize_embedded_wire_substitutions();
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    raw.normalize_scalar_arrays()
        .map_err(SliceError::InvalidInput)?;
    let mut recognized = ProjectSettingsRaw::default();
    recognized.extend(
        raw.entries()
            .filter(|(key, _)| crate::options::registry::option_definition(key).is_some())
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    Ok(recognized)
}

fn model_failure() -> SliceError {
    SliceError::InvalidInput("Loading of a model file failed.".to_owned())
}
