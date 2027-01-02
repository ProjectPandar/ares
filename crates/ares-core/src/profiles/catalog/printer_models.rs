//! Printer model grouping and similar-preset resolution
//! (`PresetComboBoxes.cpp:1150, 1243-1251, 1427`, `PresetBundle.cpp:3750-3782`).

use super::{ProfileDocument, ProfileKind, document_text};
use crate::project::raw_settings::RawConfigValue;

/// One deduplicated system printer model for the grouping list
/// (`PresetComboBoxes.cpp:1243-1251`).
#[derive(Debug, serde::Serialize)]
pub struct PrinterModel {
    pub model: String,
}

/// The selected printer as the caller holds it: upstream reads
/// `printers.get_selected_preset()`, which may be a project preset outside
/// the catalog (`PresetBundle.cpp:3752, 3755, 3765`).
#[derive(Debug, Clone, Copy)]
pub struct CurrentPrinter<'a> {
    pub name: &'a str,
    pub printer_variant: &'a str,
}

impl super::PresetCatalogHandle {
    /// System printer models in "System presets" group order
    /// (`PresetComboBoxes.cpp:1243-1251`): only `is_system` presets enter the
    /// model list — user printers stay in their own name-listed section.
    /// The group is a `std::map<wxString>` (`:1150`) appended in key order
    /// (`:1427`, no re-sort for group "System" at `:1352`); wxString compares
    /// code points, matching `String`'s `Ord`. Same visibility rules as
    /// `printers()`.
    pub fn printer_models(&self) -> Vec<PrinterModel> {
        let catalog = self.catalog();
        catalog
            .printer_identities()
            .filter(|(position, model, variant)| {
                !catalog.is_user_scope(*position)
                    && catalog.is_visible_printer(*position, (model, variant))
            })
            .map(|(_, model, _)| model)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|model| PrinterModel { model })
            .collect()
    }

    /// `PresetBundle::get_similar_printer_preset` (`PresetBundle.cpp:3750-3782`):
    /// resolves a model/variant pair to a concrete preset, preferring the
    /// current preset's alias with the variant substituted, then the first
    /// candidate whose `printer_variant` matches, then the first candidate
    /// in name order (the upstream `std::map` ordering). An empty
    /// `printer_variant` restricts candidates to system presets
    /// (`:3757-3759`). A current printer outside the catalog has no alias to
    /// prefer and no model to fall back to; its passed `printer_variant` is
    /// `printer_variant_old` (`:3755`).
    pub fn similar_printer_preset(
        &self,
        printer_model: &str,
        printer_variant: &str,
        current: CurrentPrinter<'_>,
    ) -> Option<String> {
        let catalog = self.catalog();
        let current_document = catalog
            .selectable_position(ProfileKind::Machine, current.name)
            .map(|position| catalog.document(position));
        // `:3751-3754`: an empty model falls back to the current preset's.
        let printer_model = if printer_model.is_empty() {
            &document_text(current_document?, "printer_model")
        } else {
            printer_model
        };
        if printer_model.is_empty() {
            return None;
        }
        let variant_old = current.printer_variant;

        // `:3758-3763`: candidates keyed by name (std::map ordering).
        let mut candidates = std::collections::BTreeMap::new();
        for &position in catalog.selectable_positions(ProfileKind::Machine) {
            if printer_variant.is_empty() && catalog.is_user_scope(position) {
                continue;
            }
            let document = catalog.document(position);
            if document_text(document, "printer_model") == *printer_model {
                candidates.insert(document.name.clone(), document);
            }
        }
        if candidates.is_empty() {
            return None;
        }

        if let Some(document) = current_document
            .map(|document| {
                preferred_printer(
                    document,
                    current.name,
                    printer_model,
                    printer_variant,
                    variant_old,
                )
            })
            .and_then(|prefer_printer| candidates.get(&prefer_printer))
        {
            return Some(document.name.clone());
        }

        // `:3773-3781`: first candidate with a matching variant, else the
        // first in name order.
        let printer_variant = if printer_variant.is_empty() {
            variant_old
        } else {
            printer_variant
        };
        candidates
            .values()
            .find(|document| document_text(document, "printer_variant") == printer_variant)
            .map(|document| document.name.clone())
            .or_else(|| candidates.values().next().map(|d| d.name.clone()))
    }
    /// `PresetBundle::printer_preset_variant` (`PresetBundle.cpp:5566-5587`, v2.5.5): the variant
    /// a printer preset stands for when picking a nozzle.
    pub fn printer_preset_variant(&self, name: &str) -> Option<String> {
        let catalog = self.catalog();
        let position = catalog.selectable_position(ProfileKind::Machine, name)?;
        catalog_printer_preset_variant(catalog, position).ok()
    }

    /// `PresetBundle::get_printer_preset_of_variant` (`PresetBundle.cpp:5591-5629`, v2.5.5).
    /// `PresetBundle::printer_preset_variant` for an edited draft whose
    /// `nozzle_diameter` changed before saving.
    pub fn printer_preset_variant_with_nozzle_diameter(
        &self,
        name: &str,
        nozzles: &[f64],
    ) -> Option<String> {
        let catalog = self.catalog();
        let position = catalog.selectable_position(ProfileKind::Machine, name)?;
        let variant = catalog
            .resolved_values(position, &["printer_variant"])
            .ok()
            .and_then(|values| values["printer_variant"].token())
            .unwrap_or_default();
        let is_user = is_user_printer(catalog, position);
        Some(printer_preset_variant_value(!is_user, &variant, nozzles))
    }

    pub fn printer_preset_of_variant(
        &self,
        printer_variant: &str,
        current: CurrentPrinter<'_>,
    ) -> Option<String> {
        let catalog = self.catalog();
        let selected_position = catalog.selectable_position(ProfileKind::Machine, current.name);
        let selected_model = selected_position
            .map(|position| {
                catalog
                    .resolved_values(position, &["printer_model"])
                    .ok()
                    .map(|values| values["printer_model"].token().unwrap_or_default())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let candidates = if selected_model.is_empty() || printer_variant.is_empty() {
            std::collections::BTreeMap::new()
        } else {
            let selected_user =
                selected_position.is_some_and(|position| is_user_printer(catalog, position));
            variant_candidates(
                catalog,
                &selected_model,
                printer_variant,
                [selected_user, !selected_user],
            )
        };
        if candidates.is_empty() {
            return self.similar_printer_preset("", printer_variant, current);
        }
        if let Some(selected_position) = selected_position
            && let Some(found) =
                selected_variant_match(catalog, selected_position, printer_variant, &candidates)
        {
            return Some(found);
        }
        candidates.into_keys().next()
    }
}

fn variant_candidates(
    catalog: &super::Catalog,
    selected_model: &str,
    printer_variant: &str,
    users: [bool; 2],
) -> std::collections::BTreeMap<String, usize> {
    let mut candidates = std::collections::BTreeMap::new();
    for user in users {
        for &position in catalog.selectable_positions(ProfileKind::Machine) {
            if variant_candidate(catalog, position, (selected_model, printer_variant, user)) {
                candidates.insert(catalog.document(position).name.clone(), position);
            }
        }
        if !candidates.is_empty() {
            break;
        }
    }
    candidates
}

fn variant_candidate(
    catalog: &super::Catalog,
    position: usize,
    (selected_model, printer_variant, user): (&str, &str, bool),
) -> bool {
    let Ok(values) = catalog.resolved_values(position, &["printer_model"]) else {
        return false;
    };
    values["printer_model"].token().unwrap_or_default() == selected_model
        && is_user_printer(catalog, position) == user
        && catalog_printer_preset_variant(catalog, position)
            .ok()
            .as_deref()
            == Some(printer_variant)
}

fn selected_variant_match(
    catalog: &super::Catalog,
    selected_position: usize,
    printer_variant: &str,
    candidates: &std::collections::BTreeMap<String, usize>,
) -> Option<String> {
    let base_position = preset_base_position(catalog, selected_position);
    [selected_position, base_position]
        .into_iter()
        .find_map(|from| {
            matching_candidate(
                catalog,
                selected_position,
                from,
                printer_variant,
                candidates,
            )
        })
}

fn matching_candidate(
    catalog: &super::Catalog,
    selected_position: usize,
    from: usize,
    printer_variant: &str,
    candidates: &std::collections::BTreeMap<String, usize>,
) -> Option<String> {
    let name = printer_variant_name(catalog, from, printer_variant);
    for (candidate_name, candidate_position) in candidates {
        let named = if from == selected_position {
            catalog.document(*candidate_position).name.clone()
        } else {
            catalog
                .document(preset_base_position(catalog, *candidate_position))
                .name
                .clone()
        };
        if named == name {
            return Some(candidate_name.clone());
        }
    }
    None
}

fn printer_variant_name(catalog: &super::Catalog, from: usize, printer_variant: &str) -> String {
    let document = catalog.document(from);
    let is_system = !catalog.is_user_scope(from);
    let alias = document_text(document, "alias");
    let from_name = if is_system && !alias.is_empty() {
        alias
    } else {
        document.name.clone()
    };
    let from_variant = catalog_printer_preset_variant(catalog, from).unwrap_or_default();
    if from_variant.is_empty() {
        from_name
    } else {
        from_name.replace(&from_variant, printer_variant)
    }
}

fn is_user_printer(catalog: &super::Catalog, position: usize) -> bool {
    catalog.is_user_scope(position)
        && catalog
            .leaf_inherits(position)
            .is_some_and(|inherits| !inherits.is_empty())
}

pub(in crate::profiles) fn preset_base_position(
    catalog: &super::Catalog,
    position: usize,
) -> usize {
    let mut current = position;
    let mut seen = std::collections::BTreeSet::new();
    while catalog.is_user_scope(current) && seen.insert(current) {
        let Some(parent) = catalog.leaf_inherits(current) else {
            break;
        };
        let Some(parent_position) = catalog.parent_position(&catalog.records[current], &parent)
        else {
            break;
        };
        current = parent_position;
    }
    current
}

fn catalog_printer_preset_variant(
    catalog: &super::Catalog,
    position: usize,
) -> Result<String, crate::SliceError> {
    let values = catalog.resolved_values(position, &["printer_variant", "nozzle_diameter"])?;
    let variant = values["printer_variant"].token().unwrap_or_default();
    let nozzles: Vec<f64> = match &values["nozzle_diameter"] {
        RawConfigValue::List(values) => values
            .iter()
            .filter_map(RawConfigValue::token)
            .filter_map(|value| value.trim().parse::<f64>().ok())
            .collect(),
        value => value
            .token()
            .map(|value| {
                value
                    .split([';', ','])
                    .filter_map(|value| value.trim().parse::<f64>().ok())
                    .collect()
            })
            .unwrap_or_default(),
    };
    let is_user = is_user_printer(catalog, position);
    Ok(printer_preset_variant_value(!is_user, &variant, &nozzles))
}

/// `PresetBundle::printer_preset_variant` (`PresetBundle.cpp:5559-5587`, v2.5.5).
pub fn printer_preset_variant_value(is_system: bool, variant: &str, nozzles: &[f64]) -> String {
    if is_system
        || nozzles.is_empty()
        || nozzles
            .iter()
            .any(|&diameter| (diameter - nozzles[0]).abs() > 1e-4)
    {
        return variant.to_owned();
    }
    let mut nozzle = format!("{:.2}", nozzles[0]);
    while nozzle.ends_with('0') {
        nozzle.pop();
    }
    if nozzle.ends_with('.') {
        nozzle.push('0');
    }
    let identified = variant
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(variant.len());
    let named = &variant[..identified];
    if named.is_empty() || named == nozzle {
        variant.to_owned()
    } else {
        nozzle
    }
}

/// `PresetBundle.cpp:3765-3772`: the current preset's alias with the old
/// variant replaced; the alias derives from the explicit `alias` field, else
/// the bare preset name trimmed before `@`.
fn preferred_printer(
    document: &ProfileDocument,
    name: &str,
    printer_model: &str,
    printer_variant: &str,
    variant_old: &str,
) -> String {
    let bare = name.rsplit('/').next().unwrap_or(name);
    let derived = bare.split('@').next().unwrap_or(bare).trim_end();
    let prefer = document
        .fields
        .get("alias")
        .and_then(|value| match value {
            RawConfigValue::Text(text) if !text.is_empty() => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| derived.to_owned());
    if !printer_variant.is_empty() {
        prefer.replace(variant_old, printer_variant)
    } else if let Some(at) = prefer.find(variant_old) {
        format!(
            "{printer_model} {variant_old}{}",
            &prefer[at + variant_old.len()..]
        )
    } else {
        prefer
    }
}
