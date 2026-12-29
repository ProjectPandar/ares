use std::{io, path::Path};

use ares_core::{
    CliPresetProject, ConfigOverrides, GenerationMetadata, LoadSettingsSliceRequest, Placement,
    ProcessedGCode, SliceError, SlicedPlate, SlicerContext,
};

use crate::{
    failure::CliFailure,
    native_refresh,
    preset_sources::{
        PresetReadContext, as_load_settings_files, read_filament_files, read_setting_files,
    },
};

pub(super) struct Options<'a> {
    pub diagnostics: &'a std::cell::RefCell<crate::diagnostics::DiagnosticLog>,
    pub warnings: &'a mut crate::PositionalWarnings,
    pub settings: &'a [String],
    pub filaments: Option<&'a [String]>,
    pub datadir: Option<&'a Path>,
    pub overrides: &'a ConfigOverrides,
    pub refresh_settings: Option<&'a str>,
    pub orient: bool,
}

pub(super) fn slice(
    (input, mut admitted, plate, output): (&Path, CliPresetProject, u32, &Path),
    options: Options<'_>,
    context: SlicerContext<'_>,
    sliced_plate: &mut SlicedPlate,
    record_moves: bool,
) -> Result<Result<Option<ProcessedGCode>, SliceError>, CliFailure> {
    let mut log = options.diagnostics.borrow_mut();
    let filaments = options.filaments.unwrap_or_default();
    let mut technology = admitted.printer_technology(options.overrides);
    let (settings_files, filament_files, loaded_sources) = {
        let mut ctx = PresetReadContext::new(
            options.datadir,
            output,
            Some(&mut *log),
            Some(&mut *options.warnings),
        );
        #[cfg(target_os = "linux")]
        {
            ctx = ctx.with_plate(plate);
        }
        let settings_files = read_setting_files(options.settings, &mut ctx)?;
        let filament_files = read_filament_files(filaments, &mut technology, &mut ctx)?;
        (settings_files, filament_files, ctx.into_sources())
    };
    drop(log);
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    options.diagnostics.borrow_mut().bed_default_warning(
        options.overrides,
        admitted.bed_default_applies(options.overrides),
        crate::preset_sources::has_named_machine(&settings, &loaded_sources),
    );
    let (refresh, uptodate) = {
        let mut log = options.diagnostics.borrow_mut();
        native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir: options.datadir,
                resources_dir: None,
                settings: options.refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output,
            },
            &mut admitted,
            (&settings, &filaments, &loaded_sources),
            Some(&mut *log),
        )?
    };
    options.diagnostics.borrow_mut().project_vendors(
        admitted.upward_source().ok().flatten(),
        (&settings, &filaments, Some(&loaded_sources)),
        (refresh.as_ref(), None, uptodate),
        None,
    );
    let filename = input
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?
        .to_string_lossy();
    let is_bbl = admitted.is_bbl_family_3mf();
    let result = admitted.slice_with_load_settings_processed(
        LoadSettingsSliceRequest {
            filename: &filename,
            catalog_json: None,
            loaded_sources: Some(&loaded_sources),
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
    );
    Ok(match result {
        Err(SliceError::MissingProjectPlate(id)) if !is_bbl && plate > 0 && id == plate => Ok(None),
        result => result.map(Some),
    })
}

pub(super) fn replacement_refresh_settings<'a>(
    uptodate: bool,
    settings: Option<&'a str>,
    files: (Option<&[String]>, Option<&[String]>),
) -> Option<&'a str> {
    uptodate
        .then(|| settings.filter(|list| !list.is_empty()).unwrap_or(""))
        .filter(|_| {
            [files.0, files.1]
                .into_iter()
                .flatten()
                .flatten()
                .any(|label| !label.is_empty())
        })
}
