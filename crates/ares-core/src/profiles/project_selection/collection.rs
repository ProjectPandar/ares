mod selection;

pub(super) use selection::SelectionArgs;
use selection::{FinishArgs, apply_non_connection, inherited_name};
use serde::Serialize;
use std::sync::Arc;
mod load;
use super::{
    super::{catalog::Catalog, project_refresh::preset::connection},
    config::PresetConfig,
};
use crate::{
    ProfileKind, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};
pub(in crate::profiles::project_selection) use load::{identity, load_config};
#[derive(Clone, Debug, Serialize)]
pub struct PresetRecord {
    pub name: String,
    pub version: String,
    pub default: bool,
    pub system: bool,
    pub external: bool,
    pub project_local: bool,
    pub visible: bool,
    pub dirty: bool,
    pub filament_id: String,
    pub config: PresetConfig,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum LoadAndSelect {
    Always,
    Never,
    OnlyIfModified,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetOutcome {
    ExistingClean,
    ExistingEdited,
    ProjectLocal,
}
#[derive(Clone, Debug, Serialize)]
pub struct PresetCollectionState {
    pub outcome: PresetOutcome,
    pub selected: PresetRecord,
    pub edited: PresetRecord,
    pub dirty: bool,
    pub modified: bool,
    pub dirty_options: Vec<String>,
    #[serde(serialize_with = "serialize_records")]
    pub records: Arc<Vec<PresetRecord>>,
}
fn serialize_records<S: serde::Serializer>(
    records: &Arc<Vec<PresetRecord>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(records.as_slice(), serializer)
}
#[derive(Clone)]
pub(super) struct Collection {
    pub(super) kind: ProfileKind,
    pub(super) records: Arc<Vec<PresetRecord>>,
    renamed: Vec<(String, usize)>,
}
fn copy_compatible(from: &PresetConfig, to: &mut PresetConfig) {
    for key in ["compatible_printers", "compatible_prints"] {
        if let Some(value) = from.0.get(key) {
            to.0.insert(key.to_owned(), value.clone());
        }
    }
}

impl Collection {
    pub(super) fn load(catalog: &Catalog, kind: ProfileKind) -> Result<Self, SliceError> {
        let mut records = vec![PresetRecord {
            name: match kind {
                ProfileKind::Process => "Default Setting",
                ProfileKind::Machine => "Default Printer",
                ProfileKind::Filament => "Default Filament",
            }
            .to_owned(),
            version: "0.0.0.0".to_owned(),
            default: true,
            system: false,
            external: false,
            project_local: false,
            visible: true,
            dirty: false,
            filament_id: String::new(),
            config: PresetConfig::defaults(kind)?,
        }];
        for position in catalog.selectable_positions(kind) {
            if let Some(record) = loaded_record(catalog, kind, position)? {
                records.push(record);
            }
        }
        records[1..].sort_by(|left, right| left.name.cmp(&right.name));
        records[0].visible = !records[1..].iter().any(|record| record.visible);
        let mut renamed = Vec::new();
        for entry in catalog.system_preset_renames(kind) {
            let (position, names) = entry?;
            let name = &catalog.document(position).name;
            let index = records
                .iter()
                .position(|record| &record.name == name)
                .expect("loaded renamed system preset");
            renamed.extend(names.into_iter().map(|old| (old, index)));
        }
        Ok(Self {
            kind,
            records: Arc::new(records),
            renamed,
        })
    }

    #[cfg(test)]
    pub(super) fn matches(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.renamed == other.renamed
            && serde_json::to_value(self.records.as_slice()).ok()
                == serde_json::to_value(other.records.as_slice()).ok()
    }

    pub(super) fn add_project_presets(
        &mut self,
        presets: &[crate::project::ProjectPreset],
    ) -> Result<(), SliceError> {
        use crate::project::ProjectPresetKind;
        let mut added = Vec::new();
        for preset in presets {
            let matches = matches!(
                (self.kind, preset.kind),
                (ProfileKind::Process, ProjectPresetKind::Print)
                    | (ProfileKind::Filament, ProjectPresetKind::Filament)
                    | (ProfileKind::Machine, ProjectPresetKind::Printer)
            );
            if !matches
                || self
                    .records
                    .iter()
                    .skip(1)
                    .any(|entry| entry.name == preset.name)
            {
                continue;
            }
            let Ok(raw) =
                crate::project::raw_settings::ProjectSettingsRaw::from_embedded_preset_json(
                    &preset.bytes,
                )
            else {
                continue;
            };
            let inherits = raw
                .get("inherits")
                .and_then(|value| value.token())
                .unwrap_or_default();
            let parent = if inherits.is_empty() {
                None
            } else {
                let Some(index) = self.find(&inherits) else {
                    continue;
                };
                Some(index)
            };
            if parent.is_none()
                && !(self.kind == ProfileKind::Filament
                    && raw.contains_key("filament_extruder_variant"))
            {
                continue;
            }
            let mut config = match parent {
                Some(index) => self.records[index].config.clone(),
                None => PresetConfig::defaults(self.kind)?,
            };
            crate::profiles::preset_merge::merge_inherited_preset(&mut config.0, &raw, self.kind)?;
            config
                .0
                .normalize_wire_vector_shapes()
                .map_err(SliceError::InvalidInput)?;
            crate::profiles::preset_normalization::normalize(&mut config.0, self.kind)?;
            let version = raw
                .get("version")
                .and_then(|value| value.token())
                .unwrap_or_else(|| "0.0.0.0".to_owned());
            let filament_id = parent
                .map(|index| self.records[index].filament_id.clone())
                .unwrap_or_default();
            added.push(PresetRecord {
                name: preset.name.clone(),
                version,
                default: false,
                system: false,
                external: false,
                project_local: true,
                visible: true,
                dirty: false,
                filament_id,
                config,
            });
        }
        if added.is_empty() {
            return Ok(());
        }
        let records = Arc::make_mut(&mut self.records);
        for record in added {
            let at = 1 + records[1..].partition_point(|entry| entry.name < record.name);
            records.insert(at, record);
        }
        records[0].visible = !records[1..].iter().any(|record| record.visible);
        Ok(())
    }

    /// One user preset added, replaced or removed without rebuilding the vendor catalog.
    pub(super) fn apply_catalog_change(
        &mut self,
        catalog: &Catalog,
        kind: ProfileKind,
        name: &str,
        removed: bool,
    ) -> Result<(), SliceError> {
        if kind != self.kind {
            return Ok(());
        }
        let renamed_names: Vec<(String, String)> = self
            .renamed
            .iter()
            .filter_map(|(old, index)| {
                self.records
                    .get(*index)
                    .map(|record| (old.clone(), record.name.clone()))
            })
            .collect();
        let mut affected = affected_names(&self.records, name);
        for candidate in catalog_affected(catalog, kind, name) {
            if !affected.contains(&candidate) {
                affected.push(candidate);
            }
        }
        if !affected.iter().any(|candidate| candidate == name) {
            affected.push(name.to_owned());
        }
        let records = Arc::make_mut(&mut self.records);
        for affected_name in affected {
            let is_removed = affected_name == name && removed;
            let record = if is_removed {
                None
            } else {
                catalog
                    .selectable_position(kind, &affected_name)
                    .map(|position| loaded_record(catalog, kind, position))
                    .transpose()?
                    .flatten()
            };
            let existing = records
                .iter()
                .skip(1)
                .position(|entry| entry.name == affected_name);
            match (existing, record) {
                (Some(index), Some(record)) => records[index + 1] = record,
                (Some(index), None) => {
                    records.remove(index + 1);
                }
                (None, Some(record)) => {
                    let at = 1 + records[1..].partition_point(|entry| entry.name < record.name);
                    records.insert(at, record);
                }
                (None, None) => {}
            }
        }
        records[0].visible = !records[1..].iter().any(|record| record.visible);
        self.renamed = renamed_names
            .into_iter()
            .filter_map(|(old, name)| {
                records
                    .iter()
                    .position(|record| record.name == name)
                    .map(|index| (old, index))
            })
            .collect();
        Ok(())
    }

    /// The preset loaded from `project`, and whether its base system preset refreshed the keys `protected`
    /// does not hold (`Preset::load_external_config`, Preset.cpp:1106-1113).
    pub(super) fn materialize(
        &self,
        project: &ProjectSettingsRaw,
        protected: &std::collections::BTreeSet<String>,
    ) -> Result<(PresetConfig, bool), SliceError> {
        let mut config = PresetConfig::defaults(self.kind)?;
        config.apply_project(project)?;
        let parent = config.string("inherits");
        let base = if parent.is_empty() {
            self.find(&config.string(identity(self.kind)))
                .filter(|index| self.records[*index].system)
        } else {
            self.find(&parent)
        };
        let refreshed = !protected.is_empty() && base.is_some();
        if refreshed && let Some(index) = base {
            super::variants::refresh(
                &mut config,
                &self.records[index].config,
                protected,
                self.kind,
            )?;
        }
        Ok((config, refreshed))
    }

    pub(super) fn find(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        self.exact(name).or_else(|| {
            self.renamed
                .iter()
                .find(|(old, _)| old == name)
                .map(|(_, index)| *index)
        })
    }

    fn exact(&self, name: &str) -> Option<usize> {
        self.records.iter().position(|record| record.name == name)
    }

    // Preset.cpp:3027-3262, LoadAndSelect::Always: installed reference is never replaced by its edit.
    pub(super) fn select(
        &mut self,
        args: SelectionArgs<'_>,
    ) -> Result<PresetCollectionState, SliceError> {
        self.select_with_records(args, true)
    }

    pub(super) fn select_without_records(
        &mut self,
        args: SelectionArgs<'_>,
    ) -> Result<PresetCollectionState, SliceError> {
        self.select_with_records(args, false)
    }

    fn select_with_records(
        &mut self,
        SelectionArgs {
            mut config,
            filename,
            project_version,
            filament_id,
            select,
            preserve_compatible,
        }: SelectionArgs<'_>,
        include_records: bool,
    ) -> Result<PresetCollectionState, SliceError> {
        let identity = identity(self.kind);
        let original = config.string(identity);
        let parent = config.string("inherits");
        let found_by_name = self.find(&original);
        if let Some(index) = found_by_name.or_else(|| self.find(&parent)) {
            if matches!(select, LoadAndSelect::Never)
                && (self.records[index].name == original || self.records[index].name == parent)
                && self.records[index].config.same(&config)?
            {
                return self.finish(FinishArgs {
                    index,
                    outcome: PresetOutcome::ExistingClean,
                    edited_config: None,
                    modified: false,
                    select,
                    include_records,
                });
            }
            if self.records[index].config.same(&config)? {
                return self.finish(FinishArgs {
                    index,
                    outcome: PresetOutcome::ExistingClean,
                    edited_config: None,
                    modified: false,
                    select,
                    include_records,
                });
            }
            if matches!(select, LoadAndSelect::Always) {
                let mut edited = self.records[index].config.clone();
                apply_non_connection(&mut edited, &config, preserve_compatible);
                let modified = self.records[index].config.dirty(&edited)?.0;
                return self.finish(FinishArgs {
                    index,
                    outcome: PresetOutcome::ExistingEdited,
                    edited_config: Some(edited),
                    modified,
                    select,
                    include_records,
                });
            }
            if preserve_compatible && self.records[index].project_local {
                copy_compatible(&self.records[index].config, &mut config);
            }
            if self.records[index].project_local {
                Arc::make_mut(&mut self.records)[index].config = config;
                return self.finish(FinishArgs {
                    index,
                    outcome: PresetOutcome::ExistingEdited,
                    edited_config: None,
                    modified: false,
                    select: LoadAndSelect::Never,
                    include_records,
                });
            }
            if config.string("inherits").is_empty() {
                config.set_string("inherits", inherited_name(&self.records[index]));
            }
        }
        let prefix = if original.is_empty() {
            &parent
        } else {
            &original
        };
        let basename = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
        let mut suffix = 0;
        loop {
            let number = if suffix == 0 {
                String::new()
            } else if prefix.is_empty() {
                suffix.to_string()
            } else {
                format!("-{suffix}")
            };
            let name = format!("{prefix}{number}({basename})");
            let found = self.exact(&name);
            if let Some(index) = found
                && self.records[index].config.same(&config)?
            {
                return self.finish(FinishArgs {
                    index,
                    outcome: PresetOutcome::ExistingClean,
                    edited_config: None,
                    modified: false,
                    select,
                    include_records,
                });
            }
            if found.is_some() {
                suffix += 1;
                continue;
            }
            if self.kind == ProfileKind::Filament
                && let Some(index) = found_by_name
            {
                copy_compatible(&self.records[index].config, &mut config);
            }
            config.set_string(identity, name.clone());
            Arc::make_mut(&mut self.records).push(PresetRecord {
                name: name.clone(),
                version: version(project_version)?,
                default: false,
                system: false,
                external: true,
                project_local: true,
                visible: true,
                dirty: false,
                filament_id: filament_id.to_owned(),
                config,
            });
            Arc::make_mut(&mut self.records)[1..].sort_by(|left, right| left.name.cmp(&right.name));
            let index = self
                .records
                .iter()
                .position(|record| record.name == name)
                .expect("inserted project preset");
            return self.finish(FinishArgs {
                index,
                outcome: PresetOutcome::ProjectLocal,
                edited_config: None,
                modified: false,
                select,
                include_records,
            });
        }
    }

    fn finish(
        &mut self,
        FinishArgs {
            index,
            outcome,
            edited_config,
            modified,
            select,
            include_records,
        }: FinishArgs,
    ) -> Result<PresetCollectionState, SliceError> {
        if self.records.iter().any(|record| record.dirty) {
            for record in Arc::make_mut(&mut self.records).iter_mut() {
                record.dirty = false;
            }
        }
        let mut selected = self.records[index].clone();
        let mut edited = selected.clone();
        if !matches!(select, LoadAndSelect::Never) {
            let first_visible = index == 0;
            let visible_change =
                self.records[0].visible != first_visible || !self.records[index].visible;
            if visible_change {
                let records = Arc::make_mut(&mut self.records);
                records[0].visible = first_visible;
                records[index].visible = true;
            }
        }
        if let Some(config) = edited_config {
            edited.config = config;
        }
        let (dirty, dirty_options) = self.records[index].config.dirty(&edited.config)?;
        edited.dirty = dirty;
        selected.dirty = dirty;
        selected.visible = self.records[index].visible;
        if self.records[index].dirty != dirty {
            Arc::make_mut(&mut self.records)[index].dirty = dirty;
        }
        let records = if include_records {
            Arc::clone(&self.records)
        } else {
            Arc::new(Vec::new())
        };
        Ok(PresetCollectionState {
            outcome,
            selected,
            edited,
            dirty,
            modified,
            dirty_options,
            records,
        })
    }
}

fn catalog_affected(catalog: &Catalog, kind: ProfileKind, name: &str) -> Vec<String> {
    catalog
        .selectable_positions(kind)
        .into_iter()
        .filter(|&position| {
            catalog.chain_positions(position).is_ok_and(|chain| {
                chain
                    .iter()
                    .any(|&member| catalog.document(member).name == name)
            })
        })
        .map(|position| catalog.document(position).name.clone())
        .collect()
}

fn affected_names(records: &[PresetRecord], name: &str) -> Vec<String> {
    let mut affected = vec![name.to_owned()];
    loop {
        let before = affected.len();
        let added: Vec<String> = records
            .iter()
            .skip(1)
            .filter(|record| {
                !affected.contains(&record.name)
                    && affected.contains(&record.config.string("inherits"))
            })
            .map(|record| record.name.clone())
            .collect();
        affected.extend(added);
        if affected.len() == before {
            break;
        }
    }
    affected
}

fn loaded_record(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<Option<PresetRecord>, SliceError> {
    if catalog.missing_parent(position).is_some() {
        return Ok(None);
    }
    let document = catalog.document(position);
    let system = !catalog.is_user_scope(position);
    let (config, filament_id) = load_config(catalog, kind, position)?;
    Ok(Some(PresetRecord {
        name: document.name.clone(),
        version: version(
            document
                .fields
                .get("version")
                .and_then(RawConfigValue::token)
                .as_deref()
                .unwrap_or("0.0.0.0"),
        )?,
        default: false,
        system,
        external: false,
        project_local: false,
        visible: kind != ProfileKind::Machine || !system,
        dirty: false,
        filament_id,
        config,
    }))
}

fn version(value: &str) -> Result<String, SliceError> {
    crate::project::preset_version::parse(value)
        .ok_or_else(|| SliceError::InvalidInput(format!("invalid preset version: {value}")))
}
