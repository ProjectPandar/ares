//! `OrcaSlicer.cpp:2922-3003,3925-3934`: loaded preset compatibility and
//! flush-preparation checks shared by the CLI routes after composition.

use crate::{
    ConfigOverrides, Project, SliceError, options::flush_matrix,
    project::raw_settings::ProjectSettingsRaw,
};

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
        )?;
    }
    let raw = &project.documents().project_settings_raw;
    let mut settings = project.settings().clone();
    let filament_count = project.cli_filament_count();
    if let Some(grown) = flush_matrix::prepare_palette(&mut settings, raw, filament_count)? {
        let mut context =
            flush_matrix::PreparationContext::capture(&ProjectSettingsRaw::default(), overrides)?;
        context.sparse_filament_slots = true;
        flush_matrix::rebuild_matrix(&mut settings, raw, &context, overrides, grown)?;
    }
    if project.settings().printer.remaining.printer_technology != crate::PrinterTechnology::Fff {
        return Err(SliceError::InvalidPrinterTechnology);
    }
    Ok(())
}
