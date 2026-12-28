#[cfg(target_os = "linux")]
use crate::result_json;
use std::{fs, io};

use crate::{
    SliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{as_load_settings_files, read_preset_files},
};

pub(super) async fn slice(
    args: &SliceArgs,
    admitted: ares_core::CliPresetProject,
    overrides: &ares_core::ConfigOverrides,
    (load_settings, load_filaments): (&[&str], &[&str]),
    (context, warnings, log): (
        ares_core::SlicerContext<'_>,
        &mut crate::PositionalWarnings,
        &mut DiagnosticLog,
    ),
) -> Result<(), CliFailure> {
    let filename = args
        .input()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?;
    let catalog = args
        .project_preset_catalog
        .as_ref()
        .map(fs::read_to_string)
        .transpose()?;
    let mut settings_files = read_preset_files(load_settings)?;
    let mut filament_files = read_preset_files(load_filaments)?;
    sanitize_presets(&mut settings_files, args.output(), warnings);
    sanitize_presets(&mut filament_files, args.output(), warnings);
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = crate::preset_sources::load(
        args.datadir.as_deref(),
        settings.iter().chain(&filaments).copied(),
    )
    .map_err(|error| match error.downcast::<ares_core::SliceError>() {
        Ok(error) => slice_error_to_failure(
            *error,
            args.output(),
            #[cfg(target_os = "linux")]
            args.plate.unwrap_or(1),
        ),
        Err(error) => CliFailure::config_file_error(
            #[cfg(target_os = "linux")]
            args.output(),
            format!("{error}\n"),
        ),
    })?;
    let refresh = crate::native_refresh::load_admitted(args, &admitted, load_filaments, log)?;
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let gcode = match admitted.slice_with_load_settings(
        ares_core::LoadSettingsSliceRequest {
            orient: args.orient == Some(1),
            filename,
            catalog_json: catalog.as_deref(),
            loaded_sources: Some(&loaded_sources),
            uptodate: args.uptodate,
            settings: &settings,
            filaments: &filaments,
            plate: args.plate,
            overrides,
            placement: ares_core::Placement::None,
            sliced_plate: &mut sliced_plate,
        },
        refresh.as_ref(),
        ares_core::GenerationMetadata::default(),
        context,
    ) {
        Ok(gcode) => gcode,
        Err(ares_core::SliceError::ModelRead(_)) => {
            return Err(CliFailure::invalid_model_input(
                args.input(),
                #[cfg(target_os = "linux")]
                args.output(),
            ));
        }
        Err(error) => {
            crate::preset_sources::log_preset_option_failure(&error, Some(log));
            // `ares slice` has no log option, so it names the reason the official CLI only logs.
            if let ares_core::SliceError::InvalidPresetFile(
                ares_core::PresetFileFailure::PresetOption(failure),
            ) = &error
                && !failure.is_refusal()
            {
                eprintln!(
                    "Loading setting file \"{}\" failed: {}",
                    failure.file,
                    failure.log_reason().trim().replace("\n - ", ": ")
                );
            }
            crate::failure::slicing::check(args, &sliced_plate, &sliced_plate.upward_machines)?;
            #[cfg(target_os = "linux")]
            let flow_spacing = matches!(&error, ares_core::SliceError::FlowSpacing(_));
            let failure = slice_error_to_failure(
                error,
                args.output(),
                #[cfg(target_os = "linux")]
                // The request above selects args.plate; CLI :5681-5690
                // selects that same one-based plate (default first), and
                // :5723/:433 records index+1 for the -50 result.
                args.plate.unwrap_or(1),
            );
            #[cfg(target_os = "linux")]
            let failure = if flow_spacing {
                failure.with_plate_metadata(args.plate.unwrap_or(1), &sliced_plate)
            } else {
                failure
            };
            #[cfg(target_os = "linux")]
            let failure = failure
                .with_slicing_warnings(args.plate.unwrap_or(1), sliced_plate.warnings)
                .with_upward_report(sliced_plate.upward_machines);
            return Err(failure);
        }
    };
    crate::failure::slicing::check(args, &sliced_plate, &sliced_plate.upward_machines)?;
    fs::write(args.output(), gcode)?;
    #[cfg(target_os = "linux")]
    result_json::Success {
        strict_mode: false,
        output: args.output(),
        plate: args.plate.unwrap_or(1),
        plate_index: args.plate.unwrap_or(0),
        upward_machines: &std::mem::take(&mut sliced_plate.upward_machines),
        downward_machines: &[],
        sliced_plate,
    }
    .write(warnings.take());
    Ok(())
}

fn sanitize_presets(
    files: &mut [crate::preset_sources::ReadPresetFile],
    report: &std::path::Path,
    warnings: &mut crate::PositionalWarnings,
) {
    for file in files {
        if file.label.is_empty() {
            continue;
        }
        let json = file.json.strip_prefix('\u{feff}').unwrap_or(&file.json);
        let Ok(sanitized) = ares_core::sanitize_preset_document(json) else {
            continue;
        };
        if sanitized.root_non_object {
            file.json = json.to_owned();
            continue;
        }
        if !sanitized.substitutions.is_empty() {
            warnings.record_preset(&file.label, report, &sanitized.substitutions);
        }
    }
}
