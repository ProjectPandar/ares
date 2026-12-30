//! `ExportConfigsDialog` preset bundle export (`CreatePresetsDialog.cpp:3606-4480`):
//! the dialog's choice lists and the five archive kinds, all owned by the
//! in-memory `PresetCatalogHandle` (the catalog is never serialized again).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ProfileKind;
use crate::SliceError;

mod archive;
mod bed;
mod choices;
mod manifest;
mod presets;
mod printer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetExportKind {
    PrinterBundle,
    FilamentBundle,
    PrinterPresets,
    FilamentPresets,
    ProcessPresets,
}

/// The three checkbox lists `ExportConfigsDialog::data_init` builds, in preset
/// collection order. `printers` are visible user printers; `filament_names`
/// are user filament groups; `process_printers` are visible system printers
/// with at least one compatible user process.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetExportChoices {
    pub printers: Vec<String>,
    pub filament_names: Vec<String>,
    pub process_printers: Vec<String>,
}

/// `bed_files` maps the resolved `bed_custom_texture` / `bed_custom_model`
/// value (browser `<hash>/<name>`) to its bytes; absent or invalid entries are
/// skipped like native missing/unreadable files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetExportRequest {
    pub kind: PresetExportKind,
    pub selected: Vec<String>,
    pub bed_files: BTreeMap<String, Vec<u8>>,
    /// Local time `%Y%m%d%H%M%S`, used for `bundle_id` and ZIP member times.
    pub local_time: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetExportArchive {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

impl super::PresetCatalogHandle {
    /// `ExportConfigsDialog::data_init`: user-visible printers, user filament
    /// names, and visible system printers that have compatible user processes.
    pub fn preset_export_choices(&self) -> Result<PresetExportChoices, SliceError> {
        choices::choices(self.catalog())
    }

    /// Export the checked names of one dialog radio as `(file name, bytes)`
    /// archives, in preset collection order. Printer and filament bundles emit
    /// one archive per checked name; the preset-only kinds emit one ZIP.
    pub fn export_preset_bundle(
        &self,
        request: &PresetExportRequest,
    ) -> Result<Vec<PresetExportArchive>, SliceError> {
        let catalog = self.catalog();
        let time = archive::parse_local_time(&request.local_time)?;
        let choices = choices::choices(catalog)?;
        let selected = selected_set(&request.selected)?;
        match request.kind {
            PresetExportKind::PrinterBundle => {
                choices::check_selected(&choices.printers, &selected)?;
                let mut out = Vec::new();
                for name in choices
                    .printers
                    .iter()
                    .filter(|name| selected.contains(*name))
                {
                    let position = catalog
                        .selectable_position(ProfileKind::Machine, name)
                        .ok_or_else(|| invalid(format!("printer preset '{name}' is missing")))?;
                    let (filaments, processes) = choices::companions(catalog, name)?;
                    let archive = presets::printer_bundle(
                        (catalog, position, &filaments, &processes),
                        &request.bed_files,
                        (&request.local_time, time),
                    )?;
                    out.push(PresetExportArchive {
                        file_name: format!("{name}.orca_printer"),
                        bytes: archive,
                    });
                }
                Ok(out)
            }
            PresetExportKind::FilamentBundle => {
                choices::check_selected(&choices.filament_names, &selected)?;
                let groups = choices::filament_groups(catalog)?;
                let mut out = Vec::new();
                for name in choices
                    .filament_names
                    .iter()
                    .filter(|name| selected.contains(*name))
                {
                    let entries = groups
                        .iter()
                        .filter(|(group, _, _)| group == name)
                        .map(|(_, position, vendor)| (*position, vendor.as_str()))
                        .collect::<Vec<_>>();
                    let archive = presets::filament_bundle(
                        catalog,
                        name,
                        &entries,
                        (&request.local_time, time),
                    )?;
                    out.push(PresetExportArchive {
                        file_name: format!("{name}.orca_filament"),
                        bytes: archive,
                    });
                }
                Ok(out)
            }
            PresetExportKind::PrinterPresets => {
                choices::check_selected(&choices.printers, &selected)?;
                if selected.is_empty() {
                    return Ok(Vec::new());
                }
                let names = choices
                    .printers
                    .iter()
                    .filter(|name| selected.contains(*name))
                    .cloned()
                    .collect::<Vec<_>>();
                let bytes = presets::printer_presets(catalog, &names, time)?;
                Ok(vec![PresetExportArchive {
                    file_name: "Printer presets.zip".to_owned(),
                    bytes,
                }])
            }
            PresetExportKind::FilamentPresets => {
                choices::check_selected(&choices.filament_names, &selected)?;
                if selected.is_empty() {
                    return Ok(Vec::new());
                }
                let groups = choices::filament_groups(catalog)?;
                let positions = groups
                    .iter()
                    .filter(|(group, _, _)| selected.contains(group))
                    .map(|(_, position, _)| *position)
                    .collect::<Vec<_>>();
                let bytes = presets::filament_presets(catalog, &positions, time)?;
                Ok(vec![PresetExportArchive {
                    file_name: "Filament presets.zip".to_owned(),
                    bytes,
                }])
            }
            PresetExportKind::ProcessPresets => {
                choices::check_selected(&choices.process_printers, &selected)?;
                if selected.is_empty() {
                    return Ok(Vec::new());
                }
                let printers = choices
                    .process_printers
                    .iter()
                    .filter(|name| selected.contains(*name))
                    .cloned()
                    .collect::<Vec<_>>();
                let bytes = presets::process_presets(catalog, &printers, time)?;
                Ok(vec![PresetExportArchive {
                    file_name: "Process presets.zip".to_owned(),
                    bytes,
                }])
            }
        }
    }
}

pub(super) fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

/// Keep only the checked names, deduplicated, and reject an empty/whitespace
/// name; membership against a kind's choice list is checked by the caller.
fn selected_set(selected: &[String]) -> Result<std::collections::BTreeSet<String>, SliceError> {
    let mut set = std::collections::BTreeSet::new();
    for name in selected {
        if name.is_empty() {
            return Err(invalid("empty preset name selected for export"));
        }
        set.insert(name.clone());
    }
    Ok(set)
}

pub(super) fn stored_document(
    catalog: &super::catalog::Catalog,
    position: usize,
) -> Result<Vec<u8>, SliceError> {
    if let Some(bytes) = catalog.stored_document(position) {
        return Ok(bytes.to_vec());
    }
    let document = catalog.document(position);
    let values = document.values();
    serde_json::to_vec(&values).map_err(|error| invalid(error.to_string()))
}
