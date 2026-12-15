use std::{io, path::Path};

use ares_core::{
    CliPresetProject, ConfigOverrides, GenerationMetadata, LoadSettingsSliceRequest, Placement,
    ProcessedGCode, SliceError, SlicedPlate, SlicerContext,
};

use crate::{
    failure::CliFailure,
    native_refresh,
    preset_sources::{as_load_settings_files, read_preset_files, sources_for_slice},
};

pub(super) struct Options<'a> {
    pub diagnostics: &'a std::cell::RefCell<crate::diagnostics::DiagnosticLog>,
    pub settings: &'a [String],
    pub filaments: Option<&'a [String]>,
    pub datadir: Option<&'a Path>,
    pub overrides: &'a ConfigOverrides,
    pub refresh_settings: Option<&'a str>,
    pub orient: bool,
}

pub(super) fn slice(
    (input, mut admitted, plate, output): (&Path, CliPresetProject<'_>, u32, &Path),
    options: Options<'_>,
    context: SlicerContext<'_>,
    sliced_plate: &mut SlicedPlate,
    record_moves: bool,
) -> Result<Result<ProcessedGCode, SliceError>, CliFailure> {
    let settings_files = read_preset_files(options.settings)?;
    let filament_files = read_preset_files(options.filaments.unwrap_or_default())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = options
        .datadir
        .map(|datadir| {
            sources_for_slice(
                Some(datadir),
                settings.iter().chain(&filaments).copied(),
                output,
                #[cfg(target_os = "linux")]
                plate,
            )
        })
        .transpose()?;
    let (refresh, uptodate) = native_refresh::load_for_replacement(
        native_refresh::RefreshInputs {
            datadir: options.datadir,
            resources_dir: None,
            settings: options.refresh_settings,
            filaments: None,
            #[cfg(target_os = "linux")]
            output,
        },
        &mut admitted,
        &settings,
        &filaments,
    )?;
    options.diagnostics.borrow_mut().project_vendors(
        admitted.upward_source().ok().flatten(),
        (&settings, &filaments),
        (refresh.as_ref(), None),
        None,
    );
    let filename = input
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?
        .to_string_lossy();
    Ok(admitted.slice_with_load_settings_processed(
        LoadSettingsSliceRequest {
            filename: &filename,
            catalog_json: None,
            loaded_sources: loaded_sources.as_ref(),
            uptodate,
            settings: &settings,
            filaments: &filaments,
            plate: Some(plate),
            overrides: options.overrides,
            placement: Placement::None,
            orient: options.orient,
            sliced_plate,
        },
        refresh.as_ref(),
        (GenerationMetadata::default(), record_moves),
        context,
    ))
}
