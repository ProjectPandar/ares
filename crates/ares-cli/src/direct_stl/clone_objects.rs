use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if !args.clone_objects.is_empty()
        && args
            .inputs
            .iter()
            .any(|input| crate::input_extension(input).as_deref() != Some("stl"))
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--clone-objects requires direct STL slicing",
        )
        .exit();
    }
}

pub(super) fn admit(args: &DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    // OrcaSlicer.cpp:1677–1690 checks prerequisites before reading the input files.
    if !args.clone_objects.is_empty()
        && (args.clone_objects.len() != args.inputs.len()
            || args
                .load_filaments
                .as_deref()
                .is_none_or(|list| list.trim_matches([' ', '\t']).is_empty()))
    {
        return Err(invalid(output));
    }
    Ok(())
}

pub(super) fn active(args: &DirectSliceArgs) -> bool {
    args.clone_objects.iter().any(|&count| count > 1)
}

pub(super) fn count(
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
