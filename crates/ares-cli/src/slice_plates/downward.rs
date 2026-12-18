use std::path::Path;

use ares_core::{CliPresetProject, DownwardMachine, UpwardMachineInput, UpwardMachineSource};

use super::options::PlateOptions;
use crate::failure::CliFailure;

pub(super) fn load(
    (args, output, admitted): (&PlateOptions<'_>, &Path, &CliPresetProject<'_>),
    (source, input): (&Option<UpwardMachineSource>, UpwardMachineInput<'_>),
) -> Result<Vec<DownwardMachine>, CliFailure> {
    let loaded = args.load_settings.is_some() || args.load_filaments.is_some();
    let identity = if loaded {
        None
    } else {
        admitted.saved_printer_identity()
    };
    crate::downward::load_with_upward(
        args.actions,
        output,
        (identity.as_ref(), args.resources_dir),
        (source.as_ref(), input),
    )
}
