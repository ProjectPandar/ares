use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn active(count: Option<i32>) -> bool {
    count.is_some_and(|count| count > 1)
}

pub(crate) fn admit(args: &mut DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    // OrcaSlicer.cpp:4938–4959 checks the effective plate before STL placement assigns plates.
    if active(args.repetitions) && args.plate_to_slice == 0 {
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
