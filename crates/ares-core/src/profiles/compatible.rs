//! Preset compatibility filtering: a byte-oriented port of
//! `Preset.cpp:771-851` (`is_compatible_with_printer` /
//! `is_compatible_with_print`), `Preset.cpp:843-850` (`printer_preset` /
//! `num_extruders` extras) and
//! `PresetCollection::update_library_profile_excluded_from`
//! (`Preset.cpp:3705-3736`): the filtering decision and its
//! source-defined error-to-true diagnostics, the print a printer selection
//! holds (`print_selection`) and the filament of each slot (`selection`).
//! The visibility bookkeeping of `update_compatible_internal` stays
//! unported.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

pub(in crate::profiles) mod checks;
mod installed;
mod print_selection;
mod selection;

pub(super) use installed::installed_filaments;
pub(super) use print_selection::compatible_print;
pub(super) use selection::select_compatible_filaments;

use super::catalog::Catalog;
use super::fragment::ProfileKind;
use crate::SliceError;
use checks::{
    ActivePrint, ActivePrinter, Candidate, active_printer, compatible_with_print,
    compatible_with_printer, expression_config, library_exclusions,
};
pub(in crate::profiles) use checks::{PrinterRule, printer_rule_matches, raw_expression_config};

pub(in crate::profiles) const ORCA_FILAMENT_LIBRARY: &str = "OrcaFilamentLibrary";

/// Filtering result serialized by the WASM adapter into the transport
/// envelope `{processes, filaments, diagnostics, missing_parents}`.
#[derive(Debug, Default, Clone, Serialize)]
pub struct FilteredPresets {
    processes: Vec<String>,
    filaments: Vec<String>,
    diagnostics: Vec<CompatibilityDiagnostic>,
    missing_parents: Vec<MissingParent>,
}

/// A preset whose `inherits` cannot be resolved; upstream skips such
/// presets at load (`Preset.cpp:1685-1691`, `PresetBundle.cpp:1521-1525`),
/// so they never appear in the filtering results.
#[derive(Debug, Clone, Serialize)]
pub struct MissingParent {
    kind: &'static str,
    name: String,
    parent: String,
}

/// Source-defined diagnostic for `Preset.cpp:781-787,830-836`: an expression
/// that fails to evaluate keeps the preset compatible and reports here.
#[derive(Debug, Clone, Serialize)]
pub struct CompatibilityDiagnostic {
    kind: &'static str,
    name: String,
    message: String,
}

/// The candidate's merged `compatible_printers` list from the compatibility reader.
pub(in crate::profiles) fn compatible_printers_for(
    catalog: &crate::profiles::catalog::Catalog,
    position: usize,
) -> Result<Option<Vec<String>>, SliceError> {
    Ok(checks::Candidate::load(catalog, position)?
        .compatible_printers()
        .map(<[String]>::to_vec))
}

/// Filter the catalog's selectable process and filament presets against the
/// named printer (and optionally the named process), returning the upstream
/// decision plus diagnostics for expressions that failed to evaluate.
pub fn filter_compatible_presets(
    catalog_json: &str,
    printer: &str,
    process: Option<&str>,
) -> Result<FilteredPresets, SliceError> {
    let catalog = Catalog::from_json(catalog_json)?;
    filter_with_catalog(&catalog, printer, process)
}

/// Compatibility of one named preset with the active printer/process
/// (`Preset.cpp:771-851`), used by SavePresetDialog's overwrite and alias rules.
pub(in crate::profiles) fn preset_compatible(
    catalog: &Catalog,
    kind: ProfileKind,
    name: &str,
    printer: Option<&str>,
    process: Option<&str>,
) -> bool {
    let Some(printer_name) = printer else {
        return true;
    };
    let Ok(printer_position) =
        selectable_without_missing_parent(catalog, ProfileKind::Machine, printer_name)
    else {
        return true;
    };
    let Ok(active_printer) = active_printer(catalog, printer_position) else {
        return true;
    };
    let Ok(position) = selectable_without_missing_parent(catalog, kind, name) else {
        return true;
    };
    let Ok(candidate) = Candidate::load(catalog, position) else {
        return true;
    };
    let excluded = library_exclusions(catalog);
    let mut diagnostics = Vec::new();
    if !compatible_with_printer(&candidate, &active_printer, &excluded, &mut diagnostics) {
        return false;
    }
    if kind == ProfileKind::Filament
        && let Some(process_name) = process
        && let Ok(active_print) = active_print(catalog, process_name)
    {
        return compatible_with_print(&candidate, Some(&active_print), &mut diagnostics);
    }
    true
}

pub(super) fn filter_with_catalog(
    catalog: &Catalog,
    printer: &str,
    process: Option<&str>,
) -> Result<FilteredPresets, SliceError> {
    let key = (printer.to_owned(), process.map(str::to_owned));
    if let Some(hit) = catalog
        .compatibility_cache
        .lock()
        .unwrap()
        .filters
        .get(&key)
        .cloned()
    {
        return Ok(hit);
    }
    let printer_position =
        selectable_without_missing_parent(catalog, ProfileKind::Machine, printer)?;
    let printer = active_printer(catalog, printer_position)?;
    let process = process
        .map(|name| active_print(catalog, name))
        .transpose()?;
    let excluded = library_exclusions(catalog);
    let mut result = FilteredPresets::default();
    for position in catalog.selectable_positions(ProfileKind::Process) {
        // Preset.cpp:1685-1691: an unresolvable inherits link keeps the
        // preset out of the collection, so it cannot be filtered.
        if let Some(link) = catalog.missing_parent(position) {
            push_missing_parent(&mut result.missing_parents, &link);
            continue;
        }
        let candidate = Candidate::load(catalog, position)?;
        if compatible_with_printer(&candidate, &printer, &excluded, &mut result.diagnostics) {
            result.processes.push(candidate.name);
        }
    }
    filter_filaments(
        catalog,
        (&printer, process.as_ref()),
        &excluded,
        &mut result,
    )?;
    catalog
        .compatibility_cache
        .lock()
        .unwrap()
        .filters
        .insert(key, result.clone());
    Ok(result)
}

pub(super) fn compatible_ams_filaments(
    catalog: &Catalog,
    printer: &str,
    process: &str,
) -> Result<Vec<String>, SliceError> {
    let position = selectable_without_missing_parent(catalog, ProfileKind::Machine, printer)?;
    let printer = active_printer(catalog, position)?;
    let process = active_print(catalog, process)?;
    let mut result = FilteredPresets::default();
    filter_filaments(
        catalog,
        (&printer, Some(&process)),
        &library_exclusions(catalog),
        &mut result,
    )?;
    Ok(result.filaments)
}

fn active_print(catalog: &Catalog, name: &str) -> Result<ActivePrint, SliceError> {
    let position = selectable_without_missing_parent(catalog, ProfileKind::Process, name)?;
    Ok(ActivePrint {
        name: name.to_owned(),
        config: expression_config(catalog, position)?,
    })
}

fn filter_filaments(
    catalog: &Catalog,
    (printer, process): (&ActivePrinter, Option<&ActivePrint>),
    excluded: &BTreeMap<usize, BTreeSet<String>>,
    result: &mut FilteredPresets,
) -> Result<(), SliceError> {
    for position in catalog.selectable_positions(ProfileKind::Filament) {
        if let Some(link) = catalog.missing_parent(position) {
            push_missing_parent(&mut result.missing_parents, &link);
            continue;
        }
        let candidate = Candidate::load(catalog, position)?;
        if compatible_with_printer(&candidate, printer, excluded, &mut result.diagnostics)
            && compatible_with_print(&candidate, process, &mut result.diagnostics)
        {
            result.filaments.push(candidate.name);
        }
    }
    Ok(())
}

/// Selected printer/process lookup: a preset whose inheritance chain has a
/// missing link is effectively absent (upstream skips it at load,
/// `Preset.cpp:1685-1691`), and the error names the missing parent.
fn selectable_without_missing_parent(
    catalog: &Catalog,
    kind: ProfileKind,
    name: &str,
) -> Result<usize, SliceError> {
    let position = catalog
        .selectable_position(kind, name)
        .ok_or_else(|| invalid(format!("{} preset '{name}' was not found", kind_str(kind))))?;
    if let Some(link) = catalog.missing_parent(position) {
        return Err(invalid(format!(
            "{} preset '{name}' is missing parent '{}'",
            kind_str(kind),
            link.parent
        )));
    }
    Ok(position)
}

fn kind_str(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
        ProfileKind::Machine => "printer",
    }
}

fn push_missing_parent(missing: &mut Vec<MissingParent>, link: &super::catalog::MissingParentLink) {
    let kind = match link.kind {
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
        ProfileKind::Machine => "machine",
    };
    if missing
        .iter()
        .any(|entry| entry.kind == kind && entry.name == link.name && entry.parent == link.parent)
    {
        return;
    }
    missing.push(MissingParent {
        kind,
        name: link.name.clone(),
        parent: link.parent.clone(),
    });
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}
