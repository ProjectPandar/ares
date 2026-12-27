use std::collections::BTreeSet;

use crate::{
    ConfigSubstitution, SliceError,
    project::{
        PackagePath, Project, ProjectArchive, ProjectPreset,
        load::{PROJECT_SETTINGS_PATH, read, settings},
        raw_settings::ProjectSettingsRaw,
    },
};

pub(super) fn global_config(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
) -> Result<(ProjectSettingsRaw, Vec<ConfigSubstitution>), SliceError> {
    if !paths.contains(&PackagePath::entry(PROJECT_SETTINGS_PATH.as_bytes())?) {
        return Ok(Default::default());
    }
    let bytes = read(archive, PROJECT_SETTINGS_PATH)?;
    // bbs_3mf.cpp:2790–2810: malformed project JSON is nonfatal, unlike archive/XML errors.
    let Ok(mut raw) =
        serde_json::from_slice::<ProjectSettingsRaw>(crate::profiles::without_utf8_bom(&bytes))
    else {
        return Ok(Default::default());
    };
    let mut substitutions = raw
        .load_embedded_values(true)
        .map_err(crate::options::json_deserialize::EmbeddedLoadError::into_slice_error)?;
    settings::normalize_embedded(&mut raw, &mut substitutions);
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    raw.normalize_scalar_arrays()
        .map_err(SliceError::InvalidInput)?;
    // `Config.cpp:1151-1154` converts authored embedded composites at load;
    // absent options are filled from registered preset defaults later.
    if !raw.load_interrupted() {
        raw.normalize_filament_values_to_variants();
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

/// `OrcaSlicer.cpp:1742-1758,1995-1996`: a non-BBL 3MF in position 0 still loads
/// `Metadata/project_settings.config` into `m_print_config` for standalone slicing
/// and as the base under `--load-settings`/`--load-filaments`.
pub(super) fn attach_cli_config(
    model: &mut Project,
    raw: ProjectSettingsRaw,
    presets: Vec<ProjectPreset>,
    substitutions: Vec<ConfigSubstitution>,
) {
    if raw.is_empty() && presets.is_empty() && substitutions.is_empty() {
        return;
    }
    model.set_cli_embedded_config(raw, presets, substitutions);
}
