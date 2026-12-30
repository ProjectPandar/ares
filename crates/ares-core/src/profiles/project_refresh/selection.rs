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
    pub(super) raw: ProjectSettingsRaw,
    pub(super) selection: PresetSelection,
    pub(super) project_presets: Vec<crate::profiles::ProjectEmbeddedPreset>,
    pub(super) excluded_from: Vec<std::collections::BTreeSet<String>>,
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
    let project_presets = project
        .documents()
        .project_presets
        .iter()
        .map(|preset| {
            let raw = crate::project::raw_settings::ProjectSettingsRaw::from_embedded_preset_json(
                &preset.bytes,
            )
            .ok();
            crate::profiles::ProjectEmbeddedPreset {
                name: preset.name.clone(),
                kind: match preset.kind {
                    crate::project::ProjectPresetKind::Print => crate::ProfileKind::Process,
                    crate::project::ProjectPresetKind::Filament => crate::ProfileKind::Filament,
                    crate::project::ProjectPresetKind::Printer => crate::ProfileKind::Machine,
                },
                parent: raw
                    .and_then(|raw| raw.get("inherits").and_then(|value| value.token()))
                    .filter(|parent| !parent.is_empty()),
            }
        })
        .collect();
    let exclusions = crate::profiles::compatible::library_exclusions(&catalog.catalog);
    let excluded_from = selection
        .filaments
        .iter()
        .map(|state| {
            catalog
                .catalog
                .selectable_position(crate::ProfileKind::Filament, &state.selected.name)
                .and_then(|position| exclusions.get(&position).cloned())
                .unwrap_or_default()
        })
        .collect();
    let mut opened = OpenedSelection {
        raw,
        selection,
        project_presets,
        excluded_from,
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
        let slots = crate::profiles::project_refresh::preset::strings(
            &project.documents().project_settings_raw,
            "filament_settings_id",
        )
        .len();
        if let Some(last) = opened.selection.filaments.last().cloned() {
            opened.selection.filaments.resize(slots, last);
        }
        if let Some(first) = opened.selection.filaments.first() {
            opened.selection.filament = first.clone();
        }
        opened.grown_columns = columns;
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
