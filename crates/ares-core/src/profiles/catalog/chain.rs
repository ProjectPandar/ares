//! Chain inspection: selectable lookup, scope/inherits metadata, and
//! the parent-first chain walk (`PresetBundle` inherits semantics).

use std::collections::BTreeSet;

use super::Catalog;
use super::Scope;
use super::{ProfileDocument, invalid};
use crate::SliceError;
use crate::profiles::ProfileKind;

pub(in crate::profiles) struct MissingParentLink {
    pub(in crate::profiles) kind: ProfileKind,
    pub(in crate::profiles) name: String,
    pub(in crate::profiles) parent: String,
}

// PresetBundle.cpp:7940-7947: derive the alias from the part before '@' when not explicit.
fn system_alias_matches(document: &ProfileDocument, name: &str) -> bool {
    let alias = super::document_text(document, "alias");
    if alias.is_empty() {
        document
            .name
            .split_once('@')
            .is_some_and(|(alias, _)| alias.trim_end() == name)
    } else {
        alias == name
    }
}

pub(in crate::profiles) fn filament_installed(
    document: &ProfileDocument,
    context: Option<&super::super::project_selection::PresetNameContext>,
) -> bool {
    let Some(context) = context else {
        return false;
    };
    let renamed = document
        .fields
        .get("renamed_from")
        .and_then(|value| value.token())
        .unwrap_or_default();
    context.installed.iter().any(|installed| {
        installed == &document.name || renamed.split(';').any(|name| name == installed)
    })
}

impl Catalog {
    /// SavePresetDialog.cpp:202-293: names and system aliases are reserved,
    /// even if absent from the current printer's compatibility list.
    pub(in crate::profiles) fn name_taken(&self, kind: ProfileKind, name: &str) -> bool {
        self.records
            .iter()
            .filter(|record| record.kind == kind)
            .any(|record| {
                let document = &record.document;
                document.name == name
                    || matches!(record.scope, Scope::Vendor(_))
                        && system_alias_matches(document, name)
            })
    }

    /// Existing preset for SavePresetDialog::check_preset_name: `(system, project, compatible)`.
    pub(in crate::profiles) fn existing_preset(
        &self,
        kind: ProfileKind,
        name: &str,
        context: Option<&super::super::project_selection::PresetNameContext>,
    ) -> Option<(bool, bool, bool)> {
        self.records
            .iter()
            .find(|record| record.kind == kind && record.document.name == name)
            .map(|record| {
                let from = super::document_text(&record.document, "from");
                let project = from.eq_ignore_ascii_case("project");
                let system = record.scope != Scope::User;
                let compatible = crate::profiles::compatible::preset_compatible(
                    self,
                    kind,
                    name,
                    context.and_then(|context| context.printer.as_deref()),
                    context.and_then(|context| context.process.as_deref()),
                );
                (system, project, compatible)
            })
    }

    pub(in crate::profiles) fn preset_info(
        &self,
        kind: ProfileKind,
        name: &str,
    ) -> Option<super::super::project_selection::PresetInfo> {
        let position = self.selectable_position(kind, name)?;
        let record = &self.records[position];
        let from = super::document_text(&record.document, "from");
        let base = super::printer_models::preset_base_position(self, position);
        Some(super::super::project_selection::PresetInfo {
            system: record.scope != Scope::User,
            project_embedded: from.eq_ignore_ascii_case("project"),
            default: self.is_default(position),
            inherits: record.document.inherits.clone().unwrap_or_default(),
            alias: super::document_text(&record.document, "alias"),
            from_bundle: record.document.from_bundle,
            base: self.document(base).name.clone(),
        })
    }

    /// `PresetCollection::get_preset_name_by_alias(name) != name`, which only
    /// considers visible presets that are compatible or currently selected
    /// (`Preset.cpp:3891-3906`).
    pub(in crate::profiles) fn alias_taken(
        &self,
        kind: ProfileKind,
        name: &str,
        selected: Option<&str>,
        context: Option<&super::super::project_selection::PresetNameContext>,
    ) -> bool {
        self.records.iter().any(|record| {
            if record.kind != kind
                || record.document.name == name
                || !system_alias_matches(&record.document, name)
            {
                return false;
            }
            let system = record.scope != Scope::User;
            let visible = match kind {
                ProfileKind::Machine => !system,
                ProfileKind::Filament => !system || filament_installed(&record.document, context),
                ProfileKind::Process => true,
            };
            let compatible = crate::profiles::compatible::preset_compatible(
                self,
                kind,
                &record.document.name,
                context.and_then(|context| context.printer.as_deref()),
                context.and_then(|context| context.process.as_deref()),
            );
            visible && (compatible || selected == Some(record.document.name.as_str()))
        })
    }

    pub(in crate::profiles) fn children_names(&self, kind: ProfileKind, name: &str) -> Vec<String> {
        self.records
            .iter()
            .filter(|record| {
                record.kind == kind && record.document.inherits.as_deref() == Some(name)
            })
            .map(|record| record.document.name.clone())
            .collect()
    }

    pub(in crate::profiles) fn has_children(&self, kind: ProfileKind, name: &str) -> bool {
        self.records
            .iter()
            .any(|record| record.kind == kind && record.document.inherits.as_deref() == Some(name))
    }

    pub(in crate::profiles) fn can_delete_user(&self, kind: ProfileKind, name: &str) -> bool {
        let Some(record) = self.records.iter().find(|record| {
            record.scope == Scope::User && record.kind == kind && record.document.name == name
        }) else {
            return false;
        };
        let root = record
            .document
            .inherits
            .as_deref()
            .is_none_or(str::is_empty);
        !root || !self.has_children(kind, name)
    }

    pub(in crate::profiles) fn selectable_position(
        &self,
        kind: ProfileKind,
        name: &str,
    ) -> Option<usize> {
        // Preset.cpp:3894-3909: ordinary suffix lookup precedes the default prefix.
        self.selectable
            .get(&(kind, name.to_owned()))
            .copied()
            .or_else(|| {
                let position = self.default_position(kind);
                (self.document(position).name == name).then_some(position)
            })
    }

    pub(in crate::profiles) fn selectable_positions(&self, kind: ProfileKind) -> Vec<usize> {
        // Upstream iterates `m_presets` in load order (`Preset.cpp:3355`); the
        // record vector preserves vendor-then-index insertion order.
        self.records
            .iter()
            .enumerate()
            .filter(|(position, record)| {
                record.kind == kind
                    && self.selectable.get(&(kind, record.document.name.clone())) == Some(position)
            })
            .map(|(position, _)| position)
            .collect()
    }

    pub(in crate::profiles) fn system_preset_renames(
        &self,
        kind: ProfileKind,
    ) -> impl Iterator<Item = Result<(usize, Vec<String>), SliceError>> + '_ {
        self.selectable_positions(kind)
            .into_iter()
            .filter_map(move |position| {
                if !matches!(self.records[position].scope, Scope::Vendor(_)) {
                    return None;
                }
                let value = self.document(position).fields.get("renamed_from")?;
                if self.missing_parent(position).is_some() {
                    return None;
                }
                Some(
                    crate::options::unescape_strings_cstyle(&value.token().unwrap_or_default())
                        .map(|names| (position, names))
                        .map_err(SliceError::InvalidInput),
                )
            })
    }

    pub(in crate::profiles) fn is_user_scope(&self, position: usize) -> bool {
        self.records[position].scope == Scope::User
    }

    pub(in crate::profiles) fn is_default(&self, position: usize) -> bool {
        self.records[position].scope == Scope::Default
    }

    /// The record's own `inherits` value (`Preset::inherits` reads the stored
    /// option; `Preset.hpp:320-321`).
    pub(in crate::profiles) fn leaf_inherits(&self, position: usize) -> Option<String> {
        self.records[position]
            .document
            .inherits
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    }

    pub(in crate::profiles) fn vendor_name(&self, position: usize) -> &str {
        match self.records[position].scope {
            Scope::Vendor(index) => &self.vendor_names[index],
            Scope::Default | Scope::User => "",
        }
    }

    pub(in crate::profiles) fn vendor_id(&self, position: usize) -> Option<&str> {
        match self.records[position].scope {
            Scope::Vendor(index) => Some(&self.vendor_ids[index]),
            Scope::Default | Scope::User => None,
        }
    }

    pub(in crate::profiles) fn vendor_version(&self, position: usize) -> Option<&str> {
        match self.records[position].scope {
            Scope::Vendor(index) => Some(&self.vendor_versions[index]),
            Scope::Default | Scope::User => None,
        }
    }

    pub(in crate::profiles) fn document(&self, position: usize) -> &ProfileDocument {
        &self.records[position].document
    }

    /// The first unresolvable `inherits` link on the preset's chain, reported
    /// as (holder kind, holder name, missing parent). Upstream skips such
    /// presets at load (`Preset.cpp:1685-1691`, `PresetBundle.cpp:1521-1525`);
    /// the handle keeps them but they stay invisible to filtering until the
    /// parent arrives.
    pub(in crate::profiles) fn missing_parent(&self, position: usize) -> Option<MissingParentLink> {
        let mut position = position;
        let mut steps = self.records.len() + 1;
        loop {
            // Cycle guard: `collect_positions` reports inheritance cycles as
            // errors; this walk only needs the first missing link.
            steps = steps.saturating_sub(1);
            if steps == 0 {
                return None;
            }
            let record = &self.records[position];
            let parent = record
                .document
                .inherits
                .as_deref()
                .filter(|name| !name.is_empty())?;
            match self.parent_position(record, parent) {
                Some(next) => position = next,
                None => {
                    return Some(MissingParentLink {
                        kind: record.kind,
                        name: record.document.name.clone(),
                        parent: parent.to_owned(),
                    });
                }
            }
        }
    }

    /// Parent-first record positions for the preset at `position`.
    pub(in crate::profiles) fn chain_positions(
        &self,
        position: usize,
    ) -> Result<Vec<usize>, SliceError> {
        let mut chain = Vec::new();
        self.collect_positions(position, &mut BTreeSet::new(), &mut chain)?;
        Ok(chain)
    }

    pub(in crate::profiles) fn collect_positions(
        &self,
        position: usize,
        visiting: &mut BTreeSet<usize>,
        chain: &mut Vec<usize>,
    ) -> Result<(), SliceError> {
        if !visiting.insert(position) {
            return Err(invalid("profile inheritance cycle"));
        }
        let record = &self.records[position];
        if let Some(parent) = record
            .document
            .inherits
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            let parent_position = self.parent_position(record, parent).ok_or_else(|| {
                invalid(format!(
                    "parent profile '{parent}' was not found for '{}'",
                    record.document.name
                ))
            })?;
            self.collect_positions(parent_position, visiting, chain)?;
        }
        chain.push(position);
        Ok(())
    }
}

impl Catalog {
    pub(in crate::profiles) fn project_embedded_names(
        &self,
        kind: ProfileKind,
    ) -> std::collections::BTreeSet<String> {
        self.records
            .iter()
            .filter(|record| {
                record.kind == kind
                    && super::document_text(&record.document, "from")
                        .eq_ignore_ascii_case("project")
            })
            .map(|record| record.document.name.clone())
            .collect()
    }

    /// Project-embedded presets (`PresetBundle::get_current_project_embedded_presets`,
    /// `bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`): catalog presets whose `from` is `project`.
    pub(in crate::profiles) fn project_embedded_presets(
        &self,
    ) -> Result<Vec<crate::project::ProjectPreset>, SliceError> {
        use crate::project::{ProjectPreset, ProjectPresetKind};
        let mut result = Vec::new();
        for (position, record) in self.records.iter().enumerate() {
            let from = super::document_text(&record.document, "from");
            if !from.eq_ignore_ascii_case("project") {
                continue;
            }
            let kind = match record.kind {
                ProfileKind::Process => ProjectPresetKind::Print,
                ProfileKind::Filament => ProjectPresetKind::Filament,
                ProfileKind::Machine => ProjectPresetKind::Printer,
            };
            let kind_name = match record.kind {
                ProfileKind::Process => "process",
                ProfileKind::Filament => "filament",
                ProfileKind::Machine => "machine",
            };
            let preset_spec = crate::profiles::project_selection::spec(kind_name)?;
            let (mut config, filament_id) =
                crate::profiles::project_selection::load_config(self, record.kind, position)?;
            config.set_string(preset_spec.id, record.document.name.clone());
            let mut config_for_save = config;
            let parent_position = if record.document.inherits.is_some() {
                let chain = self.chain_positions(position)?;
                chain.len().checked_sub(2).map(|index| chain[index])
            } else {
                None
            };
            let parent = parent_position
                .map(|parent| {
                    Ok::<_, SliceError>((
                        self.document(parent).name.clone(),
                        crate::profiles::project_selection::load_config(self, record.kind, parent)?
                            .0,
                    ))
                })
                .transpose()?;
            if let Some((parent_name, parent_config)) = parent.as_ref() {
                let mut raw = crate::project::raw_settings::ProjectSettingsRaw::default();
                raw.extend(
                    record
                        .document
                        .fields
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone())),
                );
                let mut completed = crate::profiles::project_selection::embedded_config(
                    parent_config,
                    parent_name,
                    &raw,
                    record.kind,
                )?;
                completed.set_string(preset_spec.id, record.document.name.clone());
                config_for_save = completed;
            }
            let version = record
                .document
                .fields
                .get("version")
                .and_then(|value| value.token())
                .filter(|version| !version.is_empty())
                .unwrap_or_else(|| crate::ORCA_SLICER_COMPATIBILITY_VERSION.to_owned());
            let bytes = crate::profiles::project_selection::saved_document_bytes(
                crate::profiles::project_selection::SavedDocument {
                    kind: record.kind,
                    edited: &config_for_save,
                    parent: parent
                        .as_ref()
                        .map(|(parent_name, parent)| (parent_name.as_str(), parent)),
                    name: &record.document.name,
                    from: &from,
                    version: &version,
                    filament_id: &filament_id,
                },
            )?;
            result.push(ProjectPreset {
                kind,
                name: record.document.name.clone(),
                bytes,
            });
        }
        Ok(result)
    }

    pub(in crate::profiles) fn all_positions(&self, kind: ProfileKind) -> Vec<usize> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, record)| record.kind == kind)
            .map(|(position, _)| position)
            .collect()
    }
}
