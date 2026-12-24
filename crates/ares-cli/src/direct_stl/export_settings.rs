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

pub(super) fn admit_export_input(args: &DirectSliceArgs) -> bool {
    !args.inputs.is_empty()
        && args.inputs.iter().all(|input| {
            matches!(
                crate::input_extension(input).as_deref(),
                Some("3mf" | "stl" | "obj" | "amf" | "drc")
            )
        })
}
