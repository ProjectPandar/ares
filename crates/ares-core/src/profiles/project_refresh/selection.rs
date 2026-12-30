use super::super::PresetSelection;
use crate::{ConfigOverrides, Project, project::raw_settings::ProjectSettingsRaw};

use super::{ProjectPresetPolicy, SliceError};

pub(crate) fn selection(input: &str) -> Result<Option<ProjectPresetPolicy>, SliceError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Derived {
        from_project: bool,
        uptodate: Option<bool>,
        load_and_select: Option<LoadAndSelect>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum LoadAndSelect {
        Always,
    }
    let fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(input)
        .map_err(|error| SliceError::InvalidInput(format!("invalid selection JSON: {error}")))?;
    if !fields.contains_key("from_project") {
        return Ok(None);
    }
    let derived: Derived =
        serde_json::from_value(serde_json::Value::Object(fields)).map_err(|error| {
            SliceError::InvalidInput(format!(
                "project-derived and explicit selections are exclusive: {error}"
            ))
        })?;
    if !derived.from_project {
        return Err(SliceError::InvalidInput(
            "from_project must be true".to_owned(),
        ));
    }
    let policy = match (derived.load_and_select, derived.uptodate) {
        (Some(LoadAndSelect::Always), None) => ProjectPresetPolicy::Always,
        (None, uptodate) => ProjectPresetPolicy::Cli {
            uptodate: uptodate.unwrap_or(false),
        },
        (Some(_), Some(_)) => {
            return Err(SliceError::InvalidInput(
                "uptodate and load_and_select are exclusive".to_owned(),
            ));
        }
    };
    Ok(Some(policy))
}

/// The presets the plater selected when it opened a project: `PresetBundle`'s state after
/// `load_config_model`, which every later slice reads (`full_config`, Plater.cpp:11438-11442).
pub(crate) struct OpenedSelection {
    raw: ProjectSettingsRaw,
    selection: PresetSelection,
    retained_thumbnails: bool,
}

/// PresetBundle::load_config_model (Plater.cpp:9622) selects presets at open.
pub(crate) fn select_imported_project_presets(
    project: &mut Project,
    filename: &str,
    catalog_json: &str,
    file_version: &str,
) -> Result<OpenedSelection, SliceError> {
    let catalog = super::super::project_selection::loaded_catalog(catalog_json)?;
    let (raw, selection, retained_thumbnails) = super::super::project_selection::refresh(
        &catalog,
        project,
        &project.documents().project_settings_raw,
        filename,
        Some(file_version),
    )?;
    let mut opened = OpenedSelection {
        raw,
        selection,
        retained_thumbnails,
    };
    let original_names = crate::profiles::project_refresh::preset::strings(
        &project.documents().project_settings_raw,
        "filament_settings_id",
    );
    opened.apply(project, &ConfigOverrides::default())?;
    if crate::project::grow_opened_project_filaments(project, &original_names)? {
        opened.raw = project.documents().project_settings_raw.clone();
    }
    Ok(opened)
}

impl OpenedSelection {
    pub(super) fn apply(
        &self,
        project: &mut Project,
        overrides: &ConfigOverrides,
    ) -> Result<(), SliceError> {
        project.apply_project_preset_selection(
            self.raw.clone(),
            self.selection.clone(),
            overrides,
            self.retained_thumbnails,
        )
    }
}
