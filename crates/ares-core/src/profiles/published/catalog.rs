//! Catalog view used by the published material overlay.

use crate::PublishedMaterialEntry;
use crate::SliceError;
use crate::profiles::catalog::generic_library_name;
use crate::profiles::compatible::published_filament_candidates;
use crate::profiles::project_selection::PresetRecord;
use crate::profiles::{PresetCatalogHandle, PresetSelection};

use super::keys::{normalize_filament_type, publish_base_key};

/// `setting_id` of each selected filament preset, for the Publish dialog's material entries.
pub fn publish_setting_ids(
    catalog_json: &str,
    names: &[String],
) -> Result<Vec<String>, SliceError> {
    let loaded = crate::profiles::project_selection::loaded_catalog(catalog_json)?;
    let candidates = published_filament_candidates(&loaded.catalog, None, None, &[])?;
    Ok(names
        .iter()
        .map(|name| {
            candidates
                .iter()
                .find(|candidate| candidate.name == *name)
                .map(|candidate| candidate.setting_id.clone())
                .unwrap_or_default()
        })
        .collect())
}

pub(super) fn uniquify(base: &str, exists: &impl Fn(&str) -> bool) -> String {
    if !exists(base) {
        return base.to_owned();
    }
    let first = format!("{base} (Published)");
    if !exists(&first) {
        return first;
    }
    for index in 2.. {
        let candidate = format!("{base} (Published {index})");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

#[derive(Clone)]
pub(super) struct Candidate {
    pub name: String,
    pub alias: String,
    pub setting_id: String,
    pub renamed_from: Vec<String>,
    pub visible: bool,
    pub compatible: bool,
    pub filament_id: String,
    pub filament_type: String,
    pub filament_vendor: String,
    pub position: Option<usize>,
}

pub(super) fn candidates(
    catalog: &PresetCatalogHandle,
    selection: &PresetSelection,
    installed: &[String],
) -> Result<Vec<Candidate>, SliceError> {
    let printer = selection.printer.selected.name.as_str();
    let process = selection.process.selected.name.as_str();
    let real =
        published_filament_candidates(catalog.catalog(), Some(printer), Some(process), installed)?;
    Ok(real
        .into_iter()
        .map(|candidate| Candidate {
            name: candidate.name,
            alias: candidate.alias,
            setting_id: candidate.setting_id,
            renamed_from: candidate.renamed_from,
            visible: candidate.visible,
            compatible: candidate.compatible,
            filament_id: candidate.filament_id,
            filament_type: candidate.filament_type,
            filament_vendor: candidate.filament_vendor,
            position: Some(candidate.position),
        })
        .collect())
}

pub(super) fn resolve_preset2(
    candidates: &[Candidate],
    name: &str,
    auto_match: bool,
) -> Option<String> {
    let find = |query: &str| {
        candidates
            .iter()
            .find(|candidate| {
                candidate.name == query || candidate.renamed_from.iter().any(|old| old == query)
            })
            .map(|candidate| candidate.name.clone())
    };
    if let Some(found) = find(name) {
        return Some(found);
    }
    if !auto_match {
        return None;
    }
    let altered = generic_library_name(name)?;
    find(altered.as_ref())
}

pub(super) fn candidate_score(
    candidate: &Candidate,
    entry: &PublishedMaterialEntry,
    resolved_name: &str,
) -> i32 {
    if !entry.preset_name.is_empty() && candidate.name == entry.preset_name {
        return 5;
    }
    if !resolved_name.is_empty() && candidate.name == resolved_name {
        return 5;
    }
    if !entry.preset_name.is_empty() {
        let bare = entry
            .preset_name
            .split_once('@')
            .map_or(entry.preset_name.as_str(), |(bare, _)| bare)
            .trim_end();
        if !bare.is_empty()
            && (candidate.alias == entry.preset_name
                || candidate.name == bare
                || candidate.alias == bare)
        {
            return 4;
        }
    }
    if !entry.setting_id.is_empty() && candidate.setting_id == entry.setting_id {
        return 3;
    }
    let type_ = candidate.filament_type.as_str();
    let vendor = candidate.filament_vendor.as_str();
    if !entry.filament_id.is_empty() && candidate.filament_id == entry.filament_id {
        return 2;
    }
    let required = if !entry.publish_type_value.is_empty() {
        entry.publish_type_value.clone()
    } else {
        normalize_filament_type(&entry.filament_type)
    };
    if !required.is_empty() && normalize_filament_type(type_) == required {
        if !entry.filament_vendor.is_empty() && vendor == entry.filament_vendor {
            return 1;
        }
        return 0;
    }
    -1
}

pub(super) fn referenced_elsewhere(
    slots: &[String],
    preset_name: &str,
    except_slot: usize,
) -> bool {
    slots
        .iter()
        .enumerate()
        .any(|(index, slot)| index != except_slot && slot == preset_name)
}

pub(super) struct CandidateSearch<'a> {
    pub candidates: &'a [Candidate],
    pub entry: &'a PublishedMaterialEntry,
    pub resolved_name: &'a str,
    pub slots: &'a [String],
    pub slot: usize,
}

impl CandidateSearch<'_> {
    fn best(&self, compatible_only: bool, unreferenced_only: bool) -> (i32, String) {
        let mut best_score = -1;
        let mut best_name = String::new();
        for candidate in self.candidates {
            if compatible_only && !candidate.compatible {
                continue;
            }
            let score = candidate_score(candidate, self.entry, self.resolved_name);
            if score <= best_score {
                continue;
            }
            if score < 3 && !candidate.visible {
                continue;
            }
            if unreferenced_only && referenced_elsewhere(self.slots, &candidate.name, self.slot) {
                continue;
            }
            best_score = score;
            best_name = candidate.name.clone();
        }
        (best_score, best_name)
    }

    pub(super) fn best_unreferenced(&self, compatible_only: bool) -> (i32, String) {
        self.best(compatible_only, true)
    }

    pub(super) fn find_best(&self, compatible_only: bool) -> (i32, String) {
        let strict = self.best(compatible_only, true);
        let relaxed = self.best(compatible_only, false);
        if relaxed.0 > strict.0 {
            relaxed
        } else {
            strict
        }
    }
}

pub(super) fn exact_name_by_slot(
    entries: &[PublishedMaterialEntry],
    candidates: &[Candidate],
) -> std::collections::BTreeMap<i32, String> {
    let mut resolved = std::collections::BTreeMap::new();
    for entry in entries {
        if entry.slot >= 0
            && !entry.preset_name.is_empty()
            && !resolved.contains_key(&entry.slot)
            && let Some(name) = resolve_preset2(candidates, &entry.preset_name, true)
        {
            resolved.insert(entry.slot, name);
        }
    }
    resolved
}

pub(super) fn is_mixed_definition(entry: &PublishedMaterialEntry) -> bool {
    entry
        .keys
        .iter()
        .any(|key| super::keys::is_mixed_key(publish_base_key(key)))
}

pub(super) fn first_visible(
    candidates: &[Candidate],
    slots: &[String],
    records: &[PresetRecord],
) -> String {
    candidates
        .iter()
        .find(|candidate| candidate.visible)
        .map(|candidate| candidate.name.clone())
        .or_else(|| slots.first().cloned())
        .or_else(|| {
            records
                .iter()
                .find(|record| !record.default && record.visible)
                .map(|record| record.name.clone())
        })
        .unwrap_or_default()
}
