//! Printer identity for the `Print::validate` gate, not G-code export.
use crate::{ProjectSettings, SliceError, project::raw_settings::ProjectSettingsRaw};

/// `OrcaSlicer.cpp:1730-1765,6043-6059`: preserve selected/system identity.
pub(crate) fn project_is_bbl(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    selected: Option<&str>,
) -> Result<bool, SliceError> {
    let model = &settings.printer.remaining.printer_model.0;
    let selected = selected.unwrap_or_default();
    if !model.is_empty() || !selected.is_empty() {
        return Ok(super::is_bbl_printer(model, selected, ""));
    }
    let current = &settings.project.preset.printer_settings_id.0;
    let inherited = crate::profiles::SystemNames::from_raw(raw)?;
    let system = inherited.printer(current);
    Ok(super::is_bbl_printer("", "", system))
}
