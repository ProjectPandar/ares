use std::path::Path;

use ares_core::SliceError;

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn settings_failure(
    error: SliceError,
    args: &mut DirectSliceArgs,
    output: &Path,
    destination: &Path,
) -> CliFailure {
    if crate::failure::is_preset_stage_error(&error) {
        return crate::failure::preset_stage_failure(error, &mut args.diagnostics, output);
    }
    match error {
        SliceError::PresetAdmission(_)
        | SliceError::InvalidValuesInProject(_)
        | SliceError::InvalidPresetFile(_)
            if args.selection.is_none()
                && (matches!(error, SliceError::PresetAdmission(_))
                    || destination != Path::new("-")) =>
        {
            slice_error_to_failure(
                error,
                output,
                #[cfg(target_os = "linux")]
                0,
            )
        }
        SliceError::ModelRead(_) => CliFailure::invalid_model_input(
            &args.inputs[0],
            #[cfg(target_os = "linux")]
            output,
        ),
        error => std::io::Error::other(error).into(),
    }
}

/// Writes the settings after the orientations of `--orient 1`.
pub(crate) fn write_oriented(
    args: &mut DirectSliceArgs,
    destination: &Path,
    json: &[u8],
) -> Result<(), CliFailure> {
    if args.orient == Some(1) {
        crate::inspect_load::load_oriented(args, &crate::orientation::print)?;
    }
    crate::settings_export::write(destination, json, Some(&args.diagnostics))
}

pub(super) fn admit_export_input(args: &DirectSliceArgs, _output: &Path) -> Result<(), CliFailure> {
    crate::export_stl::reject_unloadable_inputs(
        &args.inputs,
        args.outputdir.as_deref().unwrap_or(Path::new("")),
    )?;
    let accepted = if let [input] = args.inputs.as_slice()
        && crate::input_extension(input).as_deref() == Some("3mf")
    {
        true
    } else {
        !args.inputs.is_empty()
            && args.inputs.iter().all(|input| {
                matches!(
                    crate::input_extension(input).as_deref(),
                    Some("stl" | "obj" | "amf")
                )
            })
    };
    if accepted {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "--export-settings requires a saved 3MF project or STL input",
        )
        .into())
    }
}

pub(crate) fn reject_stdout_conflicts(
    destination: &Path,
    args: &DirectSliceArgs,
    _output: &Path,
) -> Result<(), CliFailure> {
    // OrcaSlicer.cpp:1453–1467 checks actions before transforms, before any input is read.
    if destination == Path::new("-")
        && let Some((_, flag)) = [
            (args.selection.is_some(), "slice"),
            (args.strict_present(), "strict"),
            (args.repetitions.is_some(), "repetitions"),
            (args.convert_unit, "convert-unit"),
            (args.arrange.requested(), "arrange"),
        ]
        .into_iter()
        .find(|(present, _)| *present)
    {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            _output,
            format!("--export-settings - cannot be combined with --{flag}\n"),
        ));
    }
    Ok(())
}

pub(super) fn early_route(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<bool, CliFailure> {
    let Some(destination) = args.export_settings.clone() else {
        return Ok(false);
    };
    reject_stdout_conflicts(&destination, args, output)?;
    let first_is_3mf = args
        .inputs
        .first()
        .and_then(|input| crate::input_extension(input))
        .as_deref()
        == Some("3mf");
    if first_is_3mf && args.selection.is_none() {
        let input = args.inputs[0].clone();
        args.diagnostics.startup_version();
        let overrides = crate::preset_sources::take_cli_config_overrides(args)?;
        crate::settings_export::run(
            (&input, &destination),
            args,
            &overrides,
            warnings,
            admission,
        )?;
        return Ok(true);
    }
    Ok(false)
}
