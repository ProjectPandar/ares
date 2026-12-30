use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn active(count: Option<i32>) -> bool {
    count.is_some_and(|count| count > 1)
}

fn refuse(args: &mut DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    // OrcaSlicer.cpp:4938–4959 checks the effective plate before STL placement assigns plates.
    args.diagnostics.error(format_args!(
        "Invalid params: can not set repetitions when slice all."
    ));
    Err(CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        String::new(),
    ))
}

pub(crate) fn admit(args: &mut DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    if active(args.repetitions) && args.plate_to_slice == 0 {
        refuse(args, output)?;
    }
    Ok(())
}

/// A BBL-like AMF keeps its selected plate selector, so repetitions are admitted
/// only when that input is last and the selector is plate 1.
pub(crate) fn admit_model(
    args: &mut DirectSliceArgs,
    output: &Path,
    allowed: bool,
) -> Result<(), CliFailure> {
    if active(args.repetitions) && args.plate_to_slice == 0 && !allowed {
        refuse(args, output)?;
    }
    Ok(())
}
