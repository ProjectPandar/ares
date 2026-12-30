//! `Tab::select_preset("", true)` (`Tab.cpp:7537-7558`): the preset selected after deleting one.

use super::{loaded::loaded_catalog, preset_editor::spec, preset_name::PresetNameContext};
use crate::{ProfileKind, SliceError};

/// The replacement selected when `name` of `kind` is deleted: its `inherits`
/// parent when it has one, else the next visible preset in byte-sorted name
/// order over system and user presets, else the one before it. Invisible
/// presets and presets with a missing parent are skipped.
pub fn preset_delete_replacement(
    catalog_json: &str,
    kind: &str,
    name: &str,
    installed_filaments: &[String],
) -> Result<Option<String>, SliceError> {
    let spec = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    delete_replacement_in(&loaded.catalog, spec.kind, name, installed_filaments)
}

pub(in crate::profiles) fn delete_replacement_in(
    catalog: &crate::profiles::catalog::Catalog,
    kind: ProfileKind,
    name: &str,
    installed_filaments: &[String],
) -> Result<Option<String>, SliceError> {
    let Some(position) = catalog.selectable_position(kind, name) else {
        return Ok(None);
    };
    if let Some(parent) = catalog.leaf_inherits(position) {
        return Ok(Some(parent));
    }
    let context = PresetNameContext {
        printer: None,
        process: None,
        installed: installed_filaments.to_vec(),
    };
    let mut names: Vec<String> = catalog
        .selectable_positions(kind)
        .into_iter()
        .filter(|position| catalog.missing_parent(*position).is_none())
        .filter(|position| visible(catalog, kind, *position, &context))
        .map(|position| catalog.document(position).name.clone())
        .collect();
    names.sort_by(|left, right| match kind {
        ProfileKind::Filament => filament_order(left, right),
        _ => left.as_bytes().cmp(right.as_bytes()),
    });
    let Some(index) = names.iter().position(|candidate| candidate == name) else {
        return Ok(None);
    };
    Ok(names
        .get(index + 1)
        .or_else(|| {
            index
                .checked_sub(1)
                .and_then(|previous| names.get(previous))
        })
        .cloned())
}

fn filament_order(left: &str, right: &str) -> std::cmp::Ordering {
    const GENERIC: &str = "Generic ";
    let left_generic = left.starts_with(GENERIC);
    let right_generic = right.starts_with(GENERIC);
    left_generic
        .cmp(&right_generic)
        .reverse()
        .then_with(|| left.as_bytes().cmp(right.as_bytes()))
}

fn visible(
    catalog: &crate::profiles::catalog::Catalog,
    kind: ProfileKind,
    position: usize,
    context: &PresetNameContext,
) -> bool {
    if catalog.is_user_scope(position) {
        return true;
    }
    match kind {
        ProfileKind::Process => true,
        ProfileKind::Machine => {
            let Ok((model, variant)) = catalog.printer_identity(position) else {
                return false;
            };
            catalog.is_visible_printer(position, (&model, &variant))
        }
        ProfileKind::Filament => {
            crate::profiles::catalog::filament_installed(catalog.document(position), Some(context))
        }
    }
}
