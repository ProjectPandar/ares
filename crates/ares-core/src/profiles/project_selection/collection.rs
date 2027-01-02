mod embedded;
pub(in crate::profiles) use embedded::embedded_config;
mod helpers;
mod record;
mod selection;

pub(super) use selection::SelectionArgs;
use selection::{FinishArgs, apply_non_connection, inherited_name};
use std::sync::Arc;
mod load;
use super::{
    super::{catalog::Catalog, project_refresh::preset::connection},
    config::PresetConfig,
};
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};
use helpers::version;
use helpers::{affected_names, catalog_affected, copy_compatible, loaded_record};
pub(in crate::profiles::project_selection) use load::identity;
pub(in crate::profiles) use load::{filament_id, load_config};
pub(super) use record::LoadAndSelect;
pub use record::{PresetCollectionState, PresetOutcome, PresetRecord};
#[derive(Clone)]
pub(super) struct Collection {
    pub(super) kind: ProfileKind,
    pub(super) records: Arc<Vec<PresetRecord>>,
    /// `m_map_system_profile_renamed`: an old system preset name and the present one.
    renamed: Vec<(String, String)>,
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
        for &position in catalog.selectable_positions(kind) {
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
            renamed.extend(names.into_iter().map(|old| (old, name.clone())));
        }
        Ok(Self {
            kind,
            records: Arc::new(records),
            renamed,
        })
    }

    /// `PresetBundle::reset_project_embedded_presets` (`Preset.cpp:2453-2483`) before another project opens.
    pub(super) fn remove_catalog_project_presets(&mut self, catalog: &Catalog) {
        let names = catalog.project_embedded_names(self.kind);
        if names.is_empty() {
            return;
        }
        let records = Arc::make_mut(&mut self.records);
        records.retain(|record| !names.contains(&record.name));
        records[0].visible = !records[1..].iter().any(|record| record.visible);
    }

    #[cfg(test)]
    pub(super) fn matches(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.renamed == other.renamed
            && serde_json::to_value(self.records.as_slice()).ok()
                == serde_json::to_value(other.records.as_slice()).ok()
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
                .and_then(|(_, present)| self.exact(present))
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
        let basename = filename
            .and_then(|name| name.rsplit(['/', '\\']).next())
            .unwrap_or(filename.unwrap_or(""));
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
