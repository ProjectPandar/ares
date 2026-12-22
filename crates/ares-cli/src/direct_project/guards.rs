use std::io;
use std::path::{Path, PathBuf};

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn output_path(args: &DirectSliceArgs, selection: i32) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new(""))
        .join(format!("plate_{}.gcode", selection.max(1)))
}

pub(super) fn reject_selection_zero_flags(
    args: &DirectSliceArgs,
    selection: i32,
) -> Result<(), CliFailure> {
    if selection == 0
        && let Some((_, flag)) = [
            (args.strict_enabled(), "--strict"),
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
