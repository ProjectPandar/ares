use std::collections::BTreeMap;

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
#[derive(Clone)]
pub(crate) struct OpenedSelection {
    pub(super) raw: ProjectSettingsRaw,
    pub(super) selection: PresetSelection,
    pub(super) project_presets: Vec<crate::profiles::ProjectEmbeddedPreset>,
    pub(super) project_preset_bytes:
        std::collections::BTreeMap<(crate::ProfileKind, String), Vec<u8>>,
    pub(super) excluded_from: Vec<std::collections::BTreeSet<String>>,
    retained_thumbnails: bool,
    grown_columns: usize,
    project_options: ProjectSettingsRaw,
    published_project: BTreeMap<String, RawConfigValue>,
    pub(super) documents: Vec<crate::profiles::OpenedPresetDocument>,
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
        Some(filename),
        Some(file_version),
        true,
    )?;
    let project_preset_bytes = project
        .documents()
        .project_presets
        .iter()
        .map(|preset| {
            (
                (
                    match preset.kind {
                        crate::project::ProjectPresetKind::Print => crate::ProfileKind::Process,
                        crate::project::ProjectPresetKind::Filament => crate::ProfileKind::Filament,
                        crate::project::ProjectPresetKind::Printer => crate::ProfileKind::Machine,
                    },
                    preset.name.clone(),
                ),
                preset.bytes.clone(),
            )
        })
        .collect();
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
        project_preset_bytes,
        excluded_from,
        retained_thumbnails,
        grown_columns: 1,
        project_options: super::super::project_selection::project_options(
            &project.documents().project_settings_raw,
        ),
        published_project: BTreeMap::new(),
        documents: Vec::new(),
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
            opened.selection.filaments.resize(names.len(), template);
        }
        if let Some(first) = opened.selection.filaments.first() {
            opened.selection.filament = first.clone();
        }
        opened.grown_columns = columns;
        opened.raw = raw;
        project.documents_mut().preset_selection =
            Some(std::sync::Arc::new(opened.selection.clone()));
    }
    opened.refresh_documents()?;
    Ok(opened)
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
    pub(crate) fn with_names(
        &self,
        catalog: &super::super::project_selection::LoadedCatalog,
        names: &crate::ProfileSelection,
    ) -> Result<Self, SliceError> {
        let selection =
            super::super::project_selection::with_names(&self.selection, catalog, names)?;
        Ok(Self {
            selection,
            ..self.clone()
        })
    }

    pub(crate) fn selected_names(&self) -> (String, String, Vec<String>) {
        let filaments = if self.selection.filaments.is_empty() {
            vec![self.selection.filament.selected.name.clone()]
        } else {
            self.selection
                .filaments
                .iter()
                .map(|state| state.selected.name.clone())
                .collect()
        };
        (
            self.selection.printer.selected.name.clone(),
            self.selection.process.selected.name.clone(),
            filaments,
        )
    }

    pub(crate) fn apply(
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
        for (key, value) in self.project_options.entries() {
            raw.insert(key.clone(), value.clone());
        }
        for (key, value) in &self.published_project {
            raw.insert(key.clone(), value.clone());
        }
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

impl OpenedSelection {
    /// `PresetBundle::load_config_file_config` published mode: overlay the
    /// published keys and material entries onto the opened receiver selection.
    pub(crate) fn apply_published(
        &mut self,
        catalog: &crate::PresetCatalogHandle,
        published: &crate::PublishedConfig,
        installed_filaments: &[String],
    ) -> Result<crate::profiles::published::PublishedOverlayOutput, SliceError> {
        let filaments = self
            .selection
            .filaments
            .iter()
            .map(|state| state.edited.config.0.clone())
            .collect::<Vec<_>>();
        let receiver_raw = self.raw.clone();
        let output = crate::profiles::published::apply_published_overlay(
            &crate::profiles::published::PublishedOverlayInput {
                catalog,
                installed_filaments,
                selection: &self.selection,
                process: &self.selection.process.edited.config.0,
                printer: &self.selection.printer.edited.config.0,
                filaments: &filaments,
                project: &self.raw,
                published,
            },
        )?;
        self.published_project = output
            .project
            .as_map()
            .iter()
            .filter(|(key, value)| receiver_raw.as_map().get(*key) != Some(*value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        self.selection.process.edited.config.0 = output.process.clone();
        self.selection.printer.edited.config.0 = output.printer.clone();
        while self.selection.filaments.len() < output.filaments.len() {
            let clone = self
                .selection
                .filaments
                .last()
                .or_else(|| self.selection.filaments.first())
                .cloned()
                .unwrap_or_else(|| self.selection.filament.clone());
            self.selection.filaments.push(clone);
        }
        self.selection.filaments.truncate(output.filaments.len());
        for (index, (state, config)) in self
            .selection
            .filaments
            .iter_mut()
            .zip(output.filaments.iter())
            .enumerate()
        {
            let name = output.slots.get(index).cloned().unwrap_or_default();
            if !name.is_empty() {
                ensure_filament_record(state, &name, config);
                state.selected.name = name.clone();
                state.edited.name = name;
            }
            state.edited.config.0 = config.clone();
            state.refresh_dirty()?;
        }
        self.selection.process.refresh_dirty()?;
        self.selection.printer.refresh_dirty()?;
        if let Some(first) = self.selection.filaments.first().cloned() {
            self.selection.filament = first;
        }
        let mut raw = output.project.clone();
        super::super::full_fff_config::full_fff_config(
            &mut raw,
            &self.selection.process,
            &self.selection.printer,
            &self.selection.filaments,
        )?;
        for (key, value) in &self.published_project {
            raw.insert(key.clone(), value.clone());
        }
        self.raw = raw;
        self.refresh_documents()?;
        Ok(output)
    }
}

fn ensure_filament_record(
    state: &mut crate::profiles::PresetCollectionState,
    name: &str,
    config: &crate::project::raw_settings::ProjectSettingsRaw,
) {
    if state.selected.name == name {
        return;
    }
    let record = state
        .records
        .iter()
        .find(|entry| entry.name == name)
        .cloned()
        .unwrap_or_else(|| crate::profiles::PresetRecord {
            name: name.to_owned(),
            version: crate::project::preset_version::parse(
                crate::ORCA_SLICER_COMPATIBILITY_VERSION,
            )
            .unwrap_or_else(|| "0.0.0.0".to_owned()),
            default: false,
            system: false,
            external: false,
            project_local: true,
            visible: true,
            dirty: false,
            filament_id: String::new(),
            config: crate::profiles::PresetConfig(config.clone()),
        });
    state.selected = record.clone();
    state.edited = record;
    state.edited.config.0 = config.clone();
}
