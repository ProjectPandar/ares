use std::io;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn reject_selection_zero_flags(
    args: &DirectSliceArgs,
    selection: i32,
) -> Result<(), CliFailure> {
    if selection == 0
        && let Some((_, flag)) = [
            (args.strict, "--strict"),
            (args.export_statistics, "--export-statistics"),
        ]
        .into_iter()
        .find(|(present, _)| *present)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{flag} is not supported with --slice 0 for a saved project"),
        )
        .into());
    }
    Ok(())
}
