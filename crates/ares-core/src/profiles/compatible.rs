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

mod checks;
pub(in crate::profiles) use checks::{config_compatible_with_printer, library_exclusions};
mod installed;
mod print_selection;
mod selection;

pub(super) use installed::installed_filaments;
pub(super) use print_selection::compatible_print;
pub(super) use selection::select_compatible_filaments;

use super::catalog::Catalog;
use super::fragment::ProfileKind;
use crate::SliceError;
pub(in crate::profiles) use checks::selection_library_exclusion_positions;
use checks::{
    ActivePrint, ActivePrinter, Candidate, active_printer, compatible_with_print,
    compatible_with_printer, expression_config,
};
pub(in crate::profiles) use checks::{PrinterRule, printer_rule_matches, raw_expression_config};

pub(in crate::profiles) const ORCA_FILAMENT_LIBRARY: &str = "OrcaFilamentLibrary";

/// Filtering result serialized by the WASM adapter into the transport
/// envelope `{processes, filaments, diagnostics, missing_parents}`.
#[derive(Debug, Default, Serialize)]
pub struct FilteredPresets {
    pub(in crate::profiles) processes: Vec<String>,
    pub(in crate::profiles) filaments: Vec<String>,
    pub(in crate::profiles) diagnostics: Vec<CompatibilityDiagnostic>,
    pub(in crate::profiles) missing_parents: Vec<MissingParent>,
}

impl FilteredPresets {
    pub(in crate::profiles) fn processes(&self) -> &[String] {
        &self.processes
    }

    pub(in crate::profiles) fn filaments(&self) -> &[String] {
        &self.filaments
    }
}

/// A preset whose `inherits` cannot be resolved; upstream skips such
/// presets at load (`Preset.cpp:1685-1691`, `PresetBundle.cpp:1521-1525`),
/// so they never appear in the filtering results.
#[derive(Debug, Serialize)]
pub struct MissingParent {
    kind: &'static str,
    name: String,
    parent: String,
}

/// Source-defined diagnostic for `Preset.cpp:781-787,830-836`: an expression
/// that fails to evaluate keeps the preset compatible and reports here.
#[derive(Debug, Serialize)]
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
    let printer_position =
        selectable_without_missing_parent(catalog, ProfileKind::Machine, printer)?;
    let printer = active_printer(catalog, printer_position)?;
    let process = process
        .map(|name| active_print(catalog, name))
        .transpose()?;
    let excluded = library_exclusions(catalog);
    let mut result = FilteredPresets::default();
    for &position in catalog.selectable_positions(ProfileKind::Process) {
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
    for &position in catalog.selectable_positions(ProfileKind::Filament) {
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

/// One filament preset candidate for the published 3MF material overlay: the
/// identity score fields only; `project_selection::load_config` loads the
/// complete config when the candidate is taken.
pub(in crate::profiles) struct PublishedFilamentCandidate {
    pub name: String,
    pub alias: String,
    pub setting_id: String,
    pub renamed_from: Vec<String>,
    pub visible: bool,
    pub compatible: bool,
    pub filament_id: String,
    pub filament_type: String,
    pub filament_vendor: String,
    pub position: usize,
}

fn first_token(value: &crate::project::raw_settings::RawConfigValue) -> Option<String> {
    value.element(0).and_then(|item| item.token())
}

fn published_filament_field(
    catalog: &Catalog,
    position: usize,
    key: &str,
) -> Result<String, SliceError> {
    let mut found = None;
    for layer in catalog.resolved_layers(position)? {
        if let Some(value) = layer.fields.get(key) {
            found = Some(first_token(value).unwrap_or_default());
        }
    }
    if let Some(value) = found {
        return Ok(value);
    }
    Ok(crate::profiles::project_refresh::keys::default_value(key)?
        .as_ref()
        .and_then(first_token)
        .unwrap_or_default())
}

fn candidate_own_text(catalog: &Catalog, position: usize, key: &str) -> String {
    catalog
        .document(position)
        .fields
        .get(key)
        .and_then(crate::project::raw_settings::RawConfigValue::token)
        .unwrap_or_default()
}

fn candidate_renamed_from(catalog: &Catalog, position: usize) -> Vec<String> {
    catalog
        .document(position)
        .fields
        .get("renamed_from")
        .and_then(crate::project::raw_settings::RawConfigValue::token)
        .and_then(|wire| crate::options::unescape_strings_cstyle(&wire).ok())
        .unwrap_or_default()
}

pub(in crate::profiles) fn published_filament_candidates(
    catalog: &Catalog,
    printer: Option<&str>,
    process: Option<&str>,
    installed: &[String],
) -> Result<Vec<PublishedFilamentCandidate>, SliceError> {
    let active_printer = printer
        .and_then(|name| catalog.selectable_position(ProfileKind::Machine, name))
        .filter(|position| catalog.missing_parent(*position).is_none())
        .map(|position| active_printer(catalog, position))
        .transpose()?;
    let active_process = match process {
        Some(name)
            if catalog
                .selectable_position(ProfileKind::Process, name)
                .is_some_and(|position| catalog.missing_parent(position).is_none()) =>
        {
            Some(active_print(catalog, name)?)
        }
        _ => None,
    };
    let excluded = library_exclusions(catalog);
    let installed: BTreeSet<&str> = installed.iter().map(String::as_str).collect();
    let mut result = Vec::new();
    for position in catalog.all_positions(ProfileKind::Filament) {
        if catalog.is_default(position) || catalog.missing_parent(position).is_some() {
            continue;
        }
        let document = catalog.document(position);
        let from_user = document
            .fields
            .get("from")
            .and_then(crate::project::raw_settings::RawConfigValue::token)
            .is_some_and(|from| from == "user");
        // Only `instantiation: false` records are absent from the loaded
        // collection (`PresetBundle.cpp:8189-8196`); Orca Filament Library
        // presets are ordinary catalogue presets (user records have no
        // instantiation flag).
        if document.instantiation.as_deref() == Some("false") && !from_user {
            continue;
        }
        let candidate = Candidate::load(catalog, position)?;
        let mut compatible = true;
        if let Some(active_printer) = active_printer.as_ref() {
            let mut diagnostics = Vec::new();
            compatible =
                compatible_with_printer(&candidate, active_printer, &excluded, &mut diagnostics);
            if compatible && let Some(active_process) = active_process.as_ref() {
                compatible =
                    compatible_with_print(&candidate, Some(active_process), &mut diagnostics);
            }
        }
        let renamed_from = candidate_renamed_from(catalog, position);
        // `Preset::set_visible_from_appconfig` (`Preset.cpp:978-1006`): user
        // presets have no vendor and stay visible; system presets are visible
        // through the AppConfig `filaments` section by current or old name.
        let visible = from_user
            || installed.contains(candidate.name.as_str())
            || renamed_from
                .iter()
                .any(|old| installed.contains(old.as_str()));
        result.push(PublishedFilamentCandidate {
            name: candidate.name,
            alias: candidate.alias,
            setting_id: candidate_own_text(catalog, position, "setting_id"),
            renamed_from,
            visible,
            compatible,
            filament_id: super::project_selection::published_filament_id(catalog, position)?,
            filament_type: published_filament_field(catalog, position, "filament_type")?,
            filament_vendor: published_filament_field(catalog, position, "filament_vendor")?,
            position,
        });
    }
    Ok(result)
}
