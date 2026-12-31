//! Embedded configuration retained by CLI's independent preset-kind loop
//! (`OrcaSlicer.cpp:1728–1760,2280–2374`). No mesh geometry is imported here.

use super::{LoadSettingsRequest, invalid};
use crate::{
    ConfigOverrides, InputFormat, OptionValueKind, PresetCatalogHandle, Project, SliceError,
    options::{flush_matrix::PreparationContext, json_deserialize, registry::option_definition},
    profiles::ProjectPresetRefresh,
    project::{
        LoadedProfileProject, SelectedProfile,
        raw_settings::{ProjectSettingsRaw, RawConfigValue},
        read_embedded_project_settings,
    },
    project_slice::compatibility::LoadedPresetNames,
};

pub(crate) fn project_for_3mf_export(
    input: (&[u8], &LoadSettingsRequest<'_>, &ConfigOverrides),
    loaded: Box<LoadedProfileProject>,
    retained_refresh: Option<ProjectPresetRefresh<'_>>,
    options: (Option<&PresetCatalogHandle>, bool, bool),
) -> Result<(Project, PreparationContext), SliceError> {
    project_for_3mf_export_with_plate(input, loaded, retained_refresh, options, None)
}

pub(crate) fn project_for_3mf_export_with_plate(
    (input, request, overrides): (&[u8], &LoadSettingsRequest<'_>, &ConfigOverrides),
    mut loaded: Box<LoadedProfileProject>,
    retained_refresh: Option<ProjectPresetRefresh<'_>>,
    (catalog, uptodate, enable_timelapse): (Option<&PresetCatalogHandle>, bool, bool),
    plate: Option<u32>,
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
                machine_file_present: false,
                printer_model: String::new(),
                machine_different: None,
                machine_listed: None,
                process: None,
                process_file_present: false,
                process_different: None,
                process_listed: None,
                embedded: Some(match &embedded_raw {
                    Some(raw) => raw.clone(),
                    None => read_embedded_project_settings(input)?,
                }),
                direct_stl_machine: None,
                machine_default_bed_type: None,
                process_sets_bed_type: false,
                filament_indices: Vec::new(),
                filament_different: Vec::new(),
                loaded_filament_names: Vec::new(),
            },
        )
    } else {
        let (composed, names) = super::compose_project_load_settings(
            (InputFormat::detect(input), input, embedded_raw.as_ref()),
            request,
            false,
        )?;
        (Some(composed), names)
    };
    // Plain tagged saved route: complement-fill machine/process/filaments
    // from the installed catalog at the merge base
    // (`OrcaSlicer.cpp:2793-2818,3167-3200`), unless a retained refresh
    // already runs.
    let catalog_refresh;
    let retained_refresh = if composed.is_none() && retained_refresh.is_none() && root_tagged {
        let cli_bbl_3mf = loaded.project().documents().cli_bbl_3mf;
        catalog_refresh = catalog.map(|catalog| {
            ProjectPresetRefresh::saved_catalog(catalog, cli_bbl_3mf).with_cli_uptodate(uptodate)
        });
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
            validate_post_process: false,
            enable_timelapse,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
            default_bed_type: names.machine_default_bed_type,
            process_sets_bed_type: names.process_sets_bed_type,
        },
        None => SelectedProfile {
            settings: &default_settings,
            profile_raw: &empty_raw,
            filament_raws: &[],
            validate_post_process: false,
            enable_timelapse,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
            default_bed_type: names.machine_default_bed_type,
            process_sets_bed_type: names.process_sets_bed_type,
        },
    };
    let (project, preparation) = Project::from_3mf_with_profiles(
        (input, "", Some(loaded)),
        profile,
        overrides,
        (plate, &crate::plater::NO_EDITS),
        None,
    )?;
    Ok((project, preparation))
}

pub(super) fn retained_config(
    (format, input, embedded_raw): (InputFormat, &[u8], Option<&ProjectSettingsRaw>),
    request: &LoadSettingsRequest<'_>,
) -> Result<Option<ProjectSettingsRaw>, SliceError> {
    if format != InputFormat::ThreeMf || !request.filaments.iter().all(|file| file.json.is_empty())
    {
        return Ok(None);
    }
    match embedded_raw {
        Some(raw) => Ok(Some(raw.clone())),
        None => read_embedded_project_settings(input).map(Some),
    }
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
