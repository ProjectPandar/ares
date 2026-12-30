use super::super::PresetSelection;
use crate::{
    ConfigOverrides, Project,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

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
    grown_columns: usize,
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
        grown_columns: 1,
    };
    let original_names = crate::profiles::project_refresh::preset::strings(
        &project.documents().project_settings_raw,
        "filament_settings_id",
    );
    opened.apply(project, &ConfigOverrides::default())?;
    if let Some(columns) = crate::project::grow_opened_project_filaments(project, &original_names)?
    {
        let raw = project.documents().project_settings_raw.clone();
        let names = crate::profiles::project_refresh::preset::strings(&raw, "filament_settings_id");
        let old_len = opened.selection.filaments.len();
        if names.len() > old_len
            && let Some(template) = last_physical_state(&opened, &raw, old_len)
        {
            opened.selection.filaments.extend(
                names[old_len..]
                    .iter()
                    .map(|name| grown_state(&template, name)),
            );
        }
        if let Some(first) = opened.selection.filaments.first() {
            opened.selection.filament = first.clone();
        }
        opened.grown_columns = columns;
        opened.raw = raw;
        project.documents_mut().preset_selection =
            Some(std::sync::Arc::new(opened.selection.clone()));
    }
    Ok(opened)
}

fn grown_state(
    template: &super::super::PresetCollectionState,
    name: &str,
) -> super::super::PresetCollectionState {
    let mut state = template.clone();
    state.selected.name = name.to_owned();
    state.edited.name = name.to_owned();
    let config = RawConfigValue::Text(name.to_owned());
    state
        .selected
        .config
        .0
        .insert("filament_settings_id".to_owned(), config.clone());
    state
        .edited
        .config
        .0
        .insert("filament_settings_id".to_owned(), config);
    state
}

fn last_physical_state(
    opened: &OpenedSelection,
    raw: &ProjectSettingsRaw,
    old_len: usize,
) -> Option<super::super::PresetCollectionState> {
    let last_physical = (0..old_len)
        .rev()
        .find(|&slot| !crate::options::slot_is_mixed(raw, slot))?;
    opened.selection.filaments.get(last_physical).cloned()
}

impl OpenedSelection {
    pub(super) fn apply(
        &self,
        project: &mut Project,
        overrides: &ConfigOverrides,
    ) -> Result<(), SliceError> {
        let mut selection = self.selection.clone();
        for edit in overrides.preset_edits() {
            let spec = super::super::project_selection::preset_editor::spec(match edit.kind {
                crate::ProfileKind::Process => "process",
                crate::ProfileKind::Machine => "machine",
                crate::ProfileKind::Filament => "filament",
            })?;
            match edit.kind {
                crate::ProfileKind::Process if selection.process.selected.name == edit.name => {
                    selection.process.edited.config =
                        edit_config(&spec, &selection.process.selected.config, edit)?;
                }
                crate::ProfileKind::Machine if selection.printer.selected.name == edit.name => {
                    selection.printer.edited.config =
                        edit_config(&spec, &selection.printer.selected.config, edit)?;
                }
                crate::ProfileKind::Filament => {
                    apply_filament_edit(&mut selection.filaments, &spec, edit)?;
                }
                _ => {}
            }
        }
        if let Some(first) = selection.filaments.first() {
            selection.filament = first.clone();
        }
        let mut raw = self.raw.clone();
        super::super::full_fff_config::full_fff_config(
            &mut raw,
            &selection.process,
            &selection.printer,
            &selection.filaments,
        )?;
        if self.grown_columns > 1 {
            crate::project::expand_filament_options(
                &mut raw,
                selection.filaments.len(),
                self.grown_columns,
            );
        }
        project.apply_project_preset_selection(raw, selection, overrides, self.retained_thumbnails)
    }
}

fn edit_config(
    spec: &super::super::project_selection::preset_editor::Spec,
    selected: &super::super::project_selection::PresetConfig,
    edit: &crate::PresetEdit,
) -> Result<super::super::project_selection::PresetConfig, SliceError> {
    let (config, _) = super::super::project_selection::preset_editor::draft(
        spec,
        selected,
        &edit.overrides,
        None,
    )?;
    Ok(config)
}

fn apply_filament_edit(
    filaments: &mut [super::super::PresetCollectionState],
    spec: &super::super::project_selection::preset_editor::Spec,
    edit: &crate::PresetEdit,
) -> Result<(), SliceError> {
    for state in filaments {
        if state.selected.name != edit.name {
            continue;
        }
        state.edited.config = edit_config(spec, &state.selected.config, edit)?;
    }
    Ok(())
}
