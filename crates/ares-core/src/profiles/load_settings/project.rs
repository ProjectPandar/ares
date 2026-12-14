//! Embedded configuration retained by CLI's independent preset-kind loop
//! (`OrcaSlicer.cpp:1728–1760,2280–2374`). No mesh geometry is imported here.

use super::{LoadSettingsRequest, invalid};
use crate::{
    ConfigOverrides, InputFormat, OptionValueKind, PresetCatalogHandle, Project, SliceError,
    options::{flush_matrix::PreparationContext, json_deserialize, registry::option_definition},
    profiles::ProjectPresetRefresh,
    project::{
        ArchiveLimits, LoadedProfileProject, PackagePath, ProjectArchive, SelectedProfile,
        raw_settings::{ProjectSettingsRaw, RawConfigValue},
    },
    project_slice::compatibility::LoadedPresetNames,
};

pub(crate) fn project_for_3mf_export(
    (input, request, overrides): (&[u8], &LoadSettingsRequest<'_>, &ConfigOverrides),
    mut loaded: Box<LoadedProfileProject>,
    retained_refresh: Option<ProjectPresetRefresh<'_>>,
    catalog: Option<&PresetCatalogHandle>,
) -> Result<(Project, PreparationContext), SliceError> {
    let embedded_raw = loaded.take_embedded_raw();
    // Exact upstream `is_bbl_3mf` (`bbs_3mf.cpp:4171-4186`): system names are
    // captured only under it, so every retained-preset fill gates on it.
    let root_tagged = loaded.project().documents().bbl_family_3mf;
    super::validate_stl_export_presets(request)?;
    let (composed, names) = if request.settings.is_empty() && request.filaments.is_empty() {
        (
            None,
            LoadedPresetNames {
                machine: None,
                printer_model: String::new(),
                process: None,
                process_different: None,
                embedded: Some(match &embedded_raw {
                    Some(raw) => raw.clone(),
                    None => read_embedded_config(input)?,
                }),
                direct_stl_machine: None,
                filament_indices: Vec::new(),
            },
        )
    } else {
        let (composed, names) =
            super::compose_project_load_settings((input, embedded_raw.as_ref()), request, false)?;
        (Some(composed), names)
    };
    // Plain tagged saved route: complement-fill machine/process/filaments
    // from the installed catalog at the merge base
    // (`OrcaSlicer.cpp:2793-2818,3167-3200`), unless a retained refresh
    // already runs.
    let catalog_refresh;
    let retained_refresh = if composed.is_none() && retained_refresh.is_none() && root_tagged {
        catalog_refresh =
            catalog.map(|handle| ProjectPresetRefresh::catalog_retained(handle.catalog()));
        catalog_refresh
    } else {
        retained_refresh
    };
    let mut default_settings = crate::ProjectSettings::default();
    default_settings
        .project
        .preset
        .printer_settings_id
        .0
        .clear();
    default_settings.project.preset.print_settings_id.0.clear();
    default_settings
        .project
        .preset
        .filament_settings_id
        .0
        .clear();
    default_settings.project.gcode.filament_ids.0.clear();
    let empty_raw = ProjectSettingsRaw::default();
    let profile = match &composed {
        Some(composed) => SelectedProfile {
            settings: composed.profile.settings(),
            profile_raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            validate_post_process: true,
            enable_timelapse: false,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
        },
        None => SelectedProfile {
            settings: &default_settings,
            profile_raw: &empty_raw,
            filament_raws: &[],
            validate_post_process: true,
            enable_timelapse: false,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
        },
    };
    let (project, preparation) = Project::from_3mf_with_profiles(
        (input, Some(loaded)),
        profile,
        overrides,
        (None, &crate::plater::NO_EDITS),
        None,
    )?;
    if names.machine.is_some() && names.process.is_none() && project.documents().bbl_family_3mf {
        let embedded = match names.embedded.or(embedded_raw) {
            Some(config) => config,
            None => read_embedded_config(input)?,
        };
        let original = embedded
            .get("print_settings_id")
            .and_then(|value| value.element(0))
            .and_then(RawConfigValue::token)
            .unwrap_or_default();
        if !original.is_empty() && project.settings().project.preset.print_settings_id.0 != original
        {
            return Err(invalid(
                "unsupported 3MF export: machine-switch project-embedded preset".to_owned(),
            ));
        }
    }
    Ok((project, preparation))
}

pub(super) fn retained_config(
    (input, embedded_raw): (&[u8], Option<&ProjectSettingsRaw>),
    request: &LoadSettingsRequest<'_>,
    names: &LoadedPresetNames,
) -> Result<Option<ProjectSettingsRaw>, SliceError> {
    if InputFormat::detect(input) != InputFormat::ThreeMf
        || !request.filaments.iter().all(|file| file.json.is_empty())
        || (names.machine.is_none() && names.process.is_none())
    {
        return Ok(None);
    }
    match embedded_raw {
        Some(raw) => Ok(Some(raw.clone())),
        None => read_embedded_config(input).map(Some),
    }
}

fn read_embedded_config(input: &[u8]) -> Result<ProjectSettingsRaw, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let path = PackagePath::root().resolve("Metadata/project_settings.config")?;
    ProjectSettingsRaw::from_embedded_json(&archive.read(&path)?)
        .map(|(raw, _)| raw)
        .map_err(|error| {
            SliceError::InvalidInput(format!("invalid embedded project settings: {error}"))
        })
}

/// CLI preset strings pass through `set_deserialize` (Config.cpp:987,
/// Config.hpp:1229) before `CLI::run` copies their first element into a slot.
pub(super) fn decode_filament_string_vectors(
    filaments: &mut [ProjectSettingsRaw],
) -> Result<(), SliceError> {
    for raw in filaments {
        let decoded = raw
            .entries()
            .filter_map(|(key, value)| {
                let RawConfigValue::Text(token) = value else {
                    return None;
                };
                option_definition(key)
                    .is_some_and(|definition| definition.kind == OptionValueKind::Strings)
                    .then(|| {
                        json_deserialize::decode(OptionValueKind::Strings, token)
                            .map(|value| (key.clone(), value))
                            .map_err(invalid)
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        raw.extend(decoded);
    }
    Ok(())
}
