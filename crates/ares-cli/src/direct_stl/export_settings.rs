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
    if matches!(error, SliceError::InvalidScaleRatio(_)) {
        // OrcaSlicer.cpp:5205-5212 refuses the scale before the first action.
        args.diagnostics.project_slice_error(None, 0, &error);
        return slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            0,
        );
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

pub(super) fn admit_export_input(args: &DirectSliceArgs) -> Result<(), CliFailure> {
    crate::export_stl::reject_unloadable_inputs(
        &args.inputs,
        args.outputdir.as_deref().unwrap_or(Path::new("")),
    )?;
    let accepted = args.inputs.iter().all(|input| {
        matches!(
            crate::input_extension(input).as_deref(),
            Some("3mf" | "stl" | "obj" | "amf" | "drc")
        )
    });
    if accepted {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "--export-settings requires a 3MF project or STL, OBJ or AMF input",
        )
        .into())
    }
}
