use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if !args.clone_objects.is_empty()
        && args.inputs.iter().any(|input| {
            !matches!(
                crate::input_extension(input).as_deref(),
                Some("stl" | "3mf")
            )
        })
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--clone-objects requires direct STL slicing",
        )
        .exit();
    }
}

pub(crate) fn admit(args: &mut DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    // OrcaSlicer.cpp:1677–1690 checks prerequisites before reading the input files.
    if args.clone_objects.is_empty() {
        return Ok(());
    }
    let count = args.clone_objects.len();
    let inputs = args.inputs.len();
    if count != inputs {
        args.diagnostics.error(format_args!(
            "clone_objects size {count} should be the same with input files size {inputs}"
        ));
        return Err(invalid(output));
    }
    if super::filament_ids::preset_count(args) == 0 {
        args.diagnostics.error(format_args!(
            "clone_objects should be used with load_filaments together"
        ));
        return Err(invalid(output));
    }
    Ok(())
}

pub(super) fn active(args: &DirectSliceArgs) -> bool {
    args.clone_objects.iter().any(|&count| count > 1)
}

pub(crate) fn count(
    args: &DirectSliceArgs,
    index: usize,
    output: &Path,
) -> Result<u16, CliFailure> {
    const MAX_CLONEABLE_SIZE: i32 = 512;
    let count = args.clone_objects.get(index).copied().unwrap_or(1).max(1);
    if count > MAX_CLONEABLE_SIZE {
        return Err(invalid(output));
    }
    Ok(count as u16)
}

fn invalid(output: &Path) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        String::new(),
    )
}
