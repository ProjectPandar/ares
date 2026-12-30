//! Dialog choice lists and compatibility grouping (`CreatePresetsDialog.cpp:4422-4480`).

use std::collections::BTreeSet;

use super::{PresetExportChoices, invalid};
use crate::SliceError;
use crate::profiles::ProfileKind;
use crate::profiles::catalog::Catalog;
use crate::profiles::compatible::{compatible_print, filter_with_catalog};

pub(super) fn choices(catalog: &Catalog) -> Result<PresetExportChoices, SliceError> {
    let mut printers = Vec::new();
    let mut process_printers = Vec::new();
    for (position, model, variant) in catalog.printer_identities() {
        if !catalog.is_visible_printer(position, (&model, &variant)) {
            continue;
        }
        let name = catalog.document(position).name.clone();
        if catalog.is_user_scope(position) {
            printers.push(name);
        } else if !catalog.is_default(position)
            && !user_processes_for_printer(catalog, &name)?.is_empty()
        {
            process_printers.push(name);
        }
    }
    let mut filament_names = Vec::new();
    for (group, _, _) in filament_groups(catalog)? {
        if !filament_names.contains(&group) {
            filament_names.push(group);
        }
    }
    Ok(PresetExportChoices {
        printers,
        filament_names,
        process_printers,
    })
}

pub(super) fn user_processes_for_printer(
    catalog: &Catalog,
    printer: &str,
) -> Result<Vec<usize>, SliceError> {
    let filtered = filter_with_catalog(catalog, printer, None)?;
    Ok(user_positions(
        catalog,
        ProfileKind::Process,
        filtered.processes(),
    ))
}

fn user_positions(catalog: &Catalog, kind: ProfileKind, names: &[String]) -> Vec<usize> {
    names
        .iter()
        .filter_map(|name| catalog.selectable_position(kind, name))
        .filter(|position| catalog.is_user_scope(*position))
        .collect()
}

/// Compatible user filaments and user processes of one user printer, in
/// preset collection order. Native `update_compatible(Always)` checks the
/// active print too; `compatible_print` selects it from the default print.
pub(super) fn companions(
    catalog: &Catalog,
    printer: &str,
) -> Result<(Vec<usize>, Vec<usize>), SliceError> {
    let selected_print = compatible_print(catalog, printer, None)?;
    let filtered = filter_with_catalog(catalog, printer, selected_print.as_deref())?;
    Ok((
        user_positions(catalog, ProfileKind::Filament, filtered.filaments()),
        user_positions(catalog, ProfileKind::Process, filtered.processes()),
    ))
}

/// One entry per user filament preset: `(group name, position, vendor)`, in
/// preset collection order. The base is `PresetCollection::get_preset_base`:
/// the nearest non-user ancestor, else the top user root, else self.
pub(super) fn filament_groups(
    catalog: &Catalog,
) -> Result<Vec<(String, usize, String)>, SliceError> {
    let mut out = Vec::new();
    for position in catalog.selectable_positions(ProfileKind::Filament) {
        if !catalog.is_user_scope(position) || catalog.missing_parent(position).is_some() {
            continue;
        }
        let chain = catalog.chain_positions(position)?;
        let base = if !catalog.is_user_scope(position) {
            position
        } else {
            chain[..chain.len().saturating_sub(1)]
                .iter()
                .rev()
                .copied()
                .find(|position| !catalog.is_user_scope(*position))
                .unwrap_or_else(|| chain.first().copied().unwrap_or(position))
        };
        let source = if catalog.is_user_scope(base) {
            catalog.document(base).name.as_str()
        } else {
            catalog.document(position).name.as_str()
        };
        let group = filament_name(source);
        let vendor = vendor_name(&machine_name(&catalog.document(base).name));
        out.push((group, position, vendor));
    }
    Ok(out)
}

pub(super) fn check_selected(
    allowed: &[String],
    selected: &BTreeSet<String>,
) -> Result<(), SliceError> {
    for name in selected {
        if !allowed.iter().any(|candidate| candidate == name) {
            return Err(invalid(format!(
                "selected preset '{name}' is not available for this export"
            )));
        }
    }
    Ok(())
}

/// `get_filament_name` (`CreatePresetsDialog.cpp:430-438`): the part before
/// `" @"`; it uses `index_at - 1` on the byte string.
fn filament_name(name: &str) -> String {
    let Some(index_at) = name.rfind('@') else {
        return name.to_owned();
    };
    if index_at == 0 {
        return name.to_owned();
    }
    String::from_utf8_lossy(&name.as_bytes()[..index_at - 1]).into_owned()
}

/// `get_machine_name` (`:420-428`): the text after the last `@`.
fn machine_name(name: &str) -> String {
    name.rsplit_once('@')
        .map_or_else(String::new, |(_, machine)| machine.to_owned())
}

/// `get_vendor_name` (`:464-475`): the first word after leading spaces.
fn vendor_name(machine: &str) -> String {
    machine
        .trim_start_matches(' ')
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_owned()
}
