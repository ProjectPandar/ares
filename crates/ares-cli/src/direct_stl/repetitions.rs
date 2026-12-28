use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if args.repetitions.is_some()
        && args.export_3mf.is_none()
        && (args.inputs.is_empty()
            || args.inputs.iter().any(|input| {
                !matches!(
                    crate::input_extension(input).as_deref(),
                    Some("stl" | "3mf")
                )
            }))
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--repetitions requires STL or 3MF slicing",
        )
        .exit();
    }
}

pub(crate) fn active(count: Option<i32>) -> bool {
    count.is_some_and(|count| count > 1)
}

pub(crate) fn admit(args: &mut DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    // OrcaSlicer.cpp:4938–4959 checks the selector before STL placement assigns plates.
    if active(args.repetitions) {
        args.diagnostics.error(format_args!(
            "Invalid params: can not set repetitions when slice all."
        ));
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    Ok(())
}
