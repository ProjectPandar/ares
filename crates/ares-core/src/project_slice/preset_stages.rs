//! `OrcaSlicer.cpp:2922-3003,3925-3934`: loaded preset compatibility and
//! flush-preparation checks shared by the CLI routes after composition.

use crate::{ConfigOverrides, Project, SliceError, options::flush_matrix};

use super::{compatibility, source::ProfileInput};

pub(crate) fn run(
    project: &Project,
    profile: ProfileInput<'_>,
    overrides: &ConfigOverrides,
    embedded_3mf: bool,
) -> Result<(), SliceError> {
    if !embedded_3mf && let Some(names) = profile.load_names {
        compatibility::reject_incompatible_load_settings(
            &project.documents().project_settings_raw,
            names,
            profile.raw,
            false,
            &[],
        )?;
    }
    check_flush_support_count(project, overrides)?;
    if project.settings().printer.remaining.printer_technology != crate::PrinterTechnology::Fff {
        return Err(SliceError::InvalidPrinterTechnology);
    }
    Ok(())
}

/// `OrcaSlicer.cpp:3925-3934`: verify `filament_is_support` count matches the
/// filament palette before `FullPrintConfig::validate(true)` (`:4277-4284`).
pub(super) fn check_flush_support_count(
    project: &Project,
    overrides: &ConfigOverrides,
) -> Result<(), SliceError> {
    let mut raw = project.documents().project_settings_raw.clone();
    let mut settings = project.settings().clone();
    if let Some(grown) =
        flush_matrix::prepare_palette(&mut settings, &raw, Some(project.cli_filament_count()))?
    {
        let mut context = flush_matrix::PreparationContext::without_saved_project(overrides);
        context.sparse_filament_slots = true;
        flush_matrix::rebuild_matrix(&mut settings, &mut raw, &context, overrides, grown)?;
    }
    Ok(())
}
