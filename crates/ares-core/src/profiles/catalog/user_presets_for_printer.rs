//! `PresetCollection::get_user_presets_for_printer` (`Preset.cpp:3452-3480`):
//! user presets whose `compatible_printers` list names one printer only, keeping
//! any parent another (not deleted) preset still inherits from.

use super::{Catalog, PresetCatalogHandle, ProfileKind, document_text};
use crate::{SliceError, project::raw_settings::RawConfigValue};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserPresetForPrinter {
    pub kind: ProfileKind,
    pub name: String,
}

impl PresetCatalogHandle {
    /// The user filament and process presets deleted with `printer`.
    pub fn user_presets_for_printer(
        &self,
        printer: &str,
    ) -> Result<Vec<UserPresetForPrinter>, SliceError> {
        let catalog = self.catalog();
        let mut result = Vec::new();
        for kind in [ProfileKind::Process, ProfileKind::Filament] {
            let positions = catalog.selectable_positions(kind);
            for position in kept_positions(catalog, &positions, printer)? {
                result.push(UserPresetForPrinter {
                    kind,
                    name: catalog.document(position).name.clone(),
                });
            }
        }
        Ok(result)
    }
}

fn kept_positions(
    catalog: &Catalog,
    positions: &[usize],
    printer: &str,
) -> Result<Vec<usize>, SliceError> {
    let mut kept = Vec::new();
    for &position in positions {
        if catalog.missing_parent(position).is_none()
            && is_user(catalog, position)
            && compatible_only_with(catalog, position, printer)?
        {
            kept.push(position);
        }
    }
    while let Some(removed) = kept
        .iter()
        .copied()
        .find(|&candidate| needed_by_other_preset(catalog, positions, &kept, candidate))
    {
        kept.retain(|&position| position != removed);
    }
    Ok(kept)
}

fn needed_by_other_preset(
    catalog: &Catalog,
    positions: &[usize],
    kept: &[usize],
    candidate: usize,
) -> bool {
    let name = &catalog.document(candidate).name;
    positions.iter().any(|&child| {
        !kept.contains(&child)
            && catalog
                .leaf_inherits(child)
                .is_some_and(|parent| parent == *name)
    })
}

fn is_user(catalog: &Catalog, position: usize) -> bool {
    if !catalog.is_user_scope(position) {
        return false;
    }
    let document = catalog.document(position);
    !document.from_bundle && !document_text(document, "from").eq_ignore_ascii_case("project")
}

fn compatible_only_with(
    catalog: &Catalog,
    position: usize,
    printer: &str,
) -> Result<bool, SliceError> {
    let values = catalog.resolved_values(position, &["compatible_printers"])?;
    let names = match values.get("compatible_printers") {
        Some(RawConfigValue::List(items)) => items
            .iter()
            .filter_map(RawConfigValue::token)
            .collect::<Vec<_>>(),
        Some(value) => value
            .token()
            .map(|text| {
                crate::options::unescape_strings_cstyle(&text).unwrap_or_else(|_| {
                    text.split([';', ','])
                        .map(|entry| entry.trim().to_owned())
                        .filter(|entry| !entry.is_empty())
                        .collect()
                })
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    Ok(!names.is_empty() && names.iter().all(|name| name == printer))
}
