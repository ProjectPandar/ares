use std::path::Path;

use ares_core::CliPresetProject;

use crate::{CliFailure, args::DirectSliceArgs, failure::slice_error_to_failure};

pub(super) fn check_post_process(
    args: &DirectSliceArgs,
    models: &[(Vec<u8>, &str)],
    (output, report): (&Path, &Path),
) -> Result<(), CliFailure> {
    let context = args
        .project_actions
        .context(ares_core::SlicerContext::new(0));
    for (input, filename) in models {
        if !Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        {
            continue;
        }
        let opened = CliPresetProject::open_3mf(input, args.allow_newer_file).map_err(|error| {
            CliFailure::import_or_export_error(
                error,
                &args.inputs,
                output,
                #[cfg(target_os = "linux")]
                report,
            )
        })?;
        opened.check_post_process(&context).map_err(|error| {
            slice_error_to_failure(
                error,
                report,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
    }
    Ok(())
}
