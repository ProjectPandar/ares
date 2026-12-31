use std::collections::{BTreeMap, BTreeSet};

use super::{AmsNoticeCode, AmsSyncRequest, AmsTray};
use crate::{
    ProfileKind, SliceError,
    options::unescape_strings_cstyle,
    profiles::{
        catalog::{Catalog, sort_key},
        compatible::{ORCA_FILAMENT_LIBRARY, compatible_ams_filaments},
    },
    project::raw_settings::RawConfigValue,
};

const GENERIC: &str = "Generic ";
const DEFAULT_FILAMENT: &str = "Default Filament";

struct Preset<'a> {
    name: &'a str,
    filament_id: String,
    material: String,
    system: bool,
    base: bool,
    compatible: bool,
    visible_library: bool,
    support: bool,
    renamed_from: Vec<String>,
}

pub(super) struct Presets<'a> {
    ordered: Vec<Preset<'a>>,
    renamed: BTreeMap<String, usize>,
}

impl<'a> Presets<'a> {
    pub(super) fn load(catalog: &'a Catalog, request: &AmsSyncRequest) -> Result<Self, SliceError> {
        let compatible: BTreeSet<_> =
            compatible_ams_filaments(catalog, &request.printer, &request.process)?
                .into_iter()
                .collect();
        let installed: BTreeSet<_> = request
            .installed_filaments
            .iter()
            .map(String::as_str)
            .collect();
        let mut ordered = catalog
            .selectable_positions(ProfileKind::Filament)
            .into_iter()
            .filter(|&position| catalog.missing_parent(position).is_none())
            .map(|position| {
                let name = &catalog.document(position).name;
                Preset::load(catalog, position, compatible.contains(name), &installed)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Preset.hpp:1022-1041 sorts only the non-default filament presets.
        ordered.sort_unstable_by_key(|p| sort_key(p.name));
        let mut renamed = BTreeMap::new();
        for (index, preset) in ordered.iter_mut().enumerate() {
            for old_name in preset.renamed_from.drain(..) {
                renamed.entry(old_name).or_insert(index);
            }
        }
        Ok(Self { ordered, renamed })
    }

    pub(super) fn match_tray<'p>(
        &'p self,
        tray: &AmsTray,
        previous: Option<&'p str>,
    ) -> Option<(&'p str, Option<AmsNoticeCode>)> {
        if tray.filament_changed == Some(false)
            && let Some(previous) = previous
        {
            return Some((previous, None));
        }
        if let Some(preset) = self
            .ordered
            .iter()
            .find(|p| p.compatible && p.base && p.filament_id == tray.filament_id)
        {
            return Some((preset.name, None));
        }
        self.fallback(&tray.filament_type, previous)
            .map(|(name, notice)| (name, Some(notice)))
    }

    fn fallback<'p>(
        &'p self,
        material: &str,
        previous: Option<&'p str>,
    ) -> Option<(&'p str, AmsNoticeCode)> {
        let has_type = self.ordered.iter().any(|p| p.material == material);
        let prefix = if material.is_empty() {
            String::new()
        } else {
            format!("{GENERIC}{material}")
        };
        if !prefix.is_empty() {
            if let Some(preset) = self
                .system_candidates()
                .find(|p| p.name.starts_with(&prefix))
            {
                return Some((preset.name, notice(has_type, true)));
            }
            if let Some(preset) = self.longest_material_match(material) {
                let prefix = format!("{GENERIC}{}", preset.material);
                return Some((
                    preset.name,
                    notice(has_type, preset.name.starts_with(&prefix)),
                ));
            }
        }
        if let Some(previous) = previous {
            let code = if has_type {
                AmsNoticeCode::IncompatibleGeneric
            } else {
                AmsNoticeCode::UnknownPrevious
            };
            return Some((previous, code));
        }
        let preset = self
            .first_generic()
            .or_else(|| self.system_candidates().next())?;
        Some((
            preset.name,
            notice(has_type, preset.name.starts_with(&prefix)),
        ))
    }

    fn longest_material_match(&self, material: &str) -> Option<&Preset<'_>> {
        let material = material.to_ascii_uppercase();
        let mut best = None;
        let mut length = 0;
        for p in self
            .system_candidates()
            .filter(|p| p.name.starts_with(GENERIC))
        {
            if p.material.len() > length
                && contains_word(&material, &p.material.to_ascii_uppercase())
            {
                length = p.material.len();
                best = Some(p);
            }
        }
        best
    }

    fn system_candidates(&self) -> impl Iterator<Item = &Preset<'_>> {
        self.ordered.iter().filter(|p| p.system && p.compatible)
    }

    fn first_generic(&self) -> Option<&Preset<'_>> {
        self.system_candidates()
            .find(|p| p.name.starts_with(GENERIC))
    }

    pub(super) fn placeholder_preset(&self) -> &str {
        self.first_generic()
            .map_or_else(|| self.first_visible(), |p| p.name)
    }

    fn find(&self, name: &str) -> Option<&Preset<'_>> {
        self.ordered
            .binary_search_by(|preset| sort_key(preset.name).cmp(&sort_key(name)))
            .ok()
            .or_else(|| self.renamed.get(name).copied())
            .map(|index| &self.ordered[index])
    }

    pub(super) fn retain_name<'p>(&self, current: &'p str, picked: &'p str) -> &'p str {
        let keep = self
            .find(current)
            .zip(self.find(picked))
            .is_some_and(|(current, picked)| {
                !current.system
                    && current.compatible
                    && !picked.filament_id.is_empty()
                    && current.filament_id == picked.filament_id
            });
        if keep { current } else { picked }
    }

    pub(super) fn system_name(&self, name: &str) -> Option<&str> {
        self.find(name).filter(|p| p.system).map(|p| p.name)
    }

    pub(super) fn is_support(&self, name: &str) -> bool {
        self.find(name).is_some_and(|preset| preset.support)
    }

    pub(super) fn name_for_padding(&self, name: &str) -> &str {
        if name == DEFAULT_FILAMENT {
            return DEFAULT_FILAMENT;
        }
        self.find(name)
            .map_or_else(|| self.first_visible(), |p| p.name)
    }

    pub(super) fn first_visible(&self) -> &str {
        // Preset.cpp:3935-3959 prefers visible library PLA, then any visible library preset.
        self.ordered
            .iter()
            .filter(|p| p.visible_library)
            .min_by_key(|p| !p.name.contains("PLA"))
            .or_else(|| self.ordered.first())
            .map_or(DEFAULT_FILAMENT, |p| p.name)
    }
}

impl<'a> Preset<'a> {
    fn load(
        catalog: &'a Catalog,
        position: usize,
        compatible: bool,
        installed: &BTreeSet<&str>,
    ) -> Result<Self, SliceError> {
        let document = catalog.document(position);
        let name = &document.name;
        let system = !catalog.is_user_scope(position);
        let renamed_from = if system {
            renamed_from(document)?
        } else {
            Vec::new()
        };
        let visible_library = catalog.vendor_id(position) == Some(ORCA_FILAMENT_LIBRARY)
            && (installed.contains(name.as_str())
                || renamed_from
                    .iter()
                    .any(|old| installed.contains(old.as_str())));
        let (material, support) = material(catalog, position)?;
        Ok(Self {
            name,
            filament_id: effective_id(catalog, position)?,
            material,
            system,
            base: system || catalog.leaf_inherits(position).is_none(),
            compatible,
            visible_library,
            support,
            renamed_from,
        })
    }
}

// PresetBundle.cpp:1137–1155 reads the first matching filament's support flag.
pub(super) fn is_support(catalog: &Catalog, id: &str) -> Result<bool, SliceError> {
    if id.is_empty() {
        return Ok(false);
    }
    let mut positions = catalog.selectable_positions(ProfileKind::Filament);
    positions.sort_unstable_by_key(|&position| sort_key(&catalog.document(position).name));
    for position in positions {
        if catalog.missing_parent(position).is_none() && effective_id(catalog, position)? == id {
            let values = catalog.resolved_values(position, &["filament_is_support"])?;
            return Ok(values["filament_is_support"]
                .element(0)
                .and_then(RawConfigValue::token)
                .is_some_and(|value| matches!(value.as_str(), "1" | "true")));
        }
    }
    Ok(false)
}

pub(super) fn effective_id(catalog: &Catalog, position: usize) -> Result<String, SliceError> {
    let chain = catalog.chain_positions(position)?;
    // Preset.cpp:1916-1928 copies the parent's ID into every inheriting user preset.
    let base = chain
        .iter()
        .rposition(|&position| !catalog.is_user_scope(position))
        .unwrap_or(0);
    Ok(chain[..=base]
        .iter()
        .rev()
        .filter_map(|&position| {
            catalog
                .document(position)
                .fields
                .get("filament_id")?
                .token()
        })
        .find(|id| !id.is_empty())
        .unwrap_or_default())
}

fn material(catalog: &Catalog, position: usize) -> Result<(String, bool), SliceError> {
    let resolved = catalog.resolved_values(position, &["filament_type", "filament_is_support"])?;
    let value = &resolved["filament_type"];
    let material = match value {
        RawConfigValue::Text(text) => unescape_strings_cstyle(text)
            .map_err(SliceError::InvalidInput)?
            .into_iter()
            .next()
            .unwrap_or_default(),
        _ => value
            .element(0)
            .and_then(RawConfigValue::token)
            .unwrap_or_default(),
    };
    let support = resolved["filament_is_support"]
        .element(0)
        .and_then(RawConfigValue::token)
        .is_some_and(|value| matches!(value.as_str(), "1" | "true"));
    Ok((material, support))
}

fn renamed_from(
    document: &crate::profiles::catalog::ProfileDocument,
) -> Result<Vec<String>, SliceError> {
    let value = document
        .fields
        .get("renamed_from")
        .and_then(RawConfigValue::token)
        .unwrap_or_default();
    let mut names = unescape_strings_cstyle(&value).map_err(SliceError::InvalidInput)?;
    let no_alias = document
        .fields
        .get("alias")
        .and_then(RawConfigValue::token)
        .is_none_or(|alias| alias.is_empty());
    if names.is_empty() && no_alias && document.name.contains('@') {
        names.push(document.name.replacen('@', "", 1));
    }
    Ok(names)
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.as_bytes();
    haystack
        .windows(needle.len())
        .enumerate()
        .any(|(index, word)| {
            word == needle.as_bytes()
                && (index == 0 || !haystack[index - 1].is_ascii_alphanumeric())
                && haystack
                    .get(index + word.len())
                    .is_none_or(|byte| !byte.is_ascii_alphanumeric())
        })
}

fn notice(has_type: bool, generic: bool) -> AmsNoticeCode {
    match (has_type, generic) {
        (true, true) => AmsNoticeCode::IncompatibleGeneric,
        (false, true) => AmsNoticeCode::UnknownGeneric,
        (true, false) => AmsNoticeCode::IncompatibleRandom,
        (false, false) => AmsNoticeCode::UnknownRandom,
    }
}
