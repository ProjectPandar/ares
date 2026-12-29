use super::super::{Project, mapped_prime_tower};
use crate::{
    ConfigOverrides, ProjectSettings, SavedProjectDiagnostic,
    project::raw_settings::ProjectSettingsRaw,
};

type LoadedNames<'a> = &'a Option<&'a crate::project_slice::compatibility::LoadedPresetNames>;

pub(super) fn prime_tower_mapping(
    project: &Project,
    merged: &mut ProjectSettingsRaw,
    settings: &ProjectSettings,
    overrides: &ConfigOverrides,
    (enable_timelapse, full_fff, cli_run, (no_names, load_names, selected)): (
        bool,
        bool,
        bool,
        (
            bool,
            Option<&crate::project_slice::compatibility::LoadedPresetNames>,
            usize,
        ),
    ),
) -> mapped_prime_tower::MappingOutcome {
    if full_fff {
        crate::profiles::FullFffGroups::store(merged);
        return mapped_prime_tower::MappingOutcome::default();
    }
    if !(cli_run && (no_names || selected > 0)) {
        return mapped_prime_tower::MappingOutcome::default();
    }
    // CLI::run:2531 requires at least one loaded filament, not one embedded filament.
    let load_names: LoadedNames<'_> = &load_names;
    mapped_prime_tower::disable_after_mapping(
        merged,
        settings,
        overrides,
        enable_timelapse,
        (
            project.documents.bbl_family_3mf,
            *load_names,
            project.bbl_removes_wrapping(),
        ),
    )
}

pub(super) fn preset_self_index_warning(
    load_names: Option<&crate::project_slice::compatibility::LoadedPresetNames>,
    cli_uptodate: bool,
    embedded_raw: &ProjectSettingsRaw,
) -> Option<SavedProjectDiagnostic> {
    (load_names.is_some_and(|names| !names.loaded_filament_names.is_empty()) || cli_uptodate)
        .then(|| embedded_raw.refreshed_self_index_warning())
        .flatten()
}
