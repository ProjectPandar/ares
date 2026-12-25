use std::{io, path::Path};

use super::ParsedInfoInput;
use crate::{
    args::DirectSliceArgs,
    failure::CliFailure,
    preset_sources::{ExportPresets, as_load_settings_files},
};

/// Logs what the preset stage reports before `--info` prints (`OrcaSlicer.cpp:2434-3270`).
pub(super) fn presets(
    args: &mut DirectSliceArgs,
    item: &ParsedInfoInput,
    presets: Option<&ExportPresets>,
    report: &Path,
) -> Result<(), CliFailure> {
    let settings = presets.map_or_else(Vec::new, |files| as_load_settings_files(&files.settings));
    let filaments = presets.map_or_else(Vec::new, |files| as_load_settings_files(&files.filaments));
    let loaded_sources = presets.map(|files| &files.sources);
    if let ParsedInfoInput::Archive { opened, .. } = item
        && let Some(source) = opened.upward_source().map_err(io::Error::other)?
    {
        let overrides = args.print_overrides.clone();
        crate::native_refresh::load_whole_project(
            args,
            (opened.is_bbl_family_3mf(), Some(source)),
            &ares_core::LoadSettingsRequest {
                loaded_sources,
                settings: &settings,
                filaments: &filaments,
                overrides: &overrides,
            },
            report,
        )?;
    } else if args.uptodate {
        args.diagnostics
            .variant_misses(None, (&settings, loaded_sources));
    }
    Ok(())
}
