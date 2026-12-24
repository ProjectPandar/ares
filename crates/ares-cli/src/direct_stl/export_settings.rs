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
        SliceError::PresetAdmission(_) | SliceError::InvalidValuesInProject(_)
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

pub(super) fn admit_export_input(args: &DirectSliceArgs) -> bool {
    if let [input] = args.inputs.as_slice()
        && input.extension().and_then(|ext| ext.to_str()) == Some("3mf")
    {
        return true;
    }
    !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn reject_stdout_conflicts(
    destination: &Path,
    args: &DirectSliceArgs,
    _output: &Path,
) -> Result<(), CliFailure> {
    // OrcaSlicer.cpp:1453–1467 checks actions before transforms, before any input is read.
    if destination == Path::new("-")
        && let Some((_, flag)) = [
            (args.selection.is_some(), "slice"),
            (args.strict_present(), "strict"),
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
    let first_is_3mf = args
        .inputs
        .first()
        .and_then(|input| crate::input_extension(input))
        .as_deref()
        == Some("3mf");
    let three_mf_count = args
        .inputs
        .iter()
        .filter(|input| crate::input_extension(input).as_deref() == Some("3mf"))
        .count();
    if first_is_3mf && three_mf_count == 1 && args.selection.is_none() {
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
    reject_stdout_conflicts(&destination, args, output)?;
    Ok(false)
}
