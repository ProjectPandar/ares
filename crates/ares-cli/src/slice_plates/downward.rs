use std::{io, path::Path};

use ares_core::{CliPresetProject, DownwardMachine, UpwardMachineInput, UpwardMachineSource};

use super::options::PlateOptions;
use crate::failure::CliFailure;

pub(super) fn load(
    (args, output, admitted): (&PlateOptions<'_>, &Path, &CliPresetProject),
    (source, input): (&Option<UpwardMachineSource>, UpwardMachineInput<'_>),
    warnings: Option<&mut crate::PositionalWarnings>,
) -> Result<Vec<DownwardMachine>, CliFailure> {
    let identity = admitted.saved_printer_identity();
    let mut machine = None;
    let (source, input) = match source {
        Some(source) => (Some(source), input),
        None => {
            let fallback = admitted
                .upward_source()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
            if let Some(fallback) = fallback {
                let resources = crate::installed_resources::resolve(args.resources_dir)?;
                machine = crate::compatible_machine::read_machine_full(Some(fallback), &resources)?;
            }
            (
                fallback,
                UpwardMachineInput::FetchOriginal(machine.as_deref()),
            )
        }
    };
    crate::downward::load_with_upward(
        args.actions,
        output,
        (identity.as_ref(), args.resources_dir),
        (source, input),
        warnings,
    )
}
