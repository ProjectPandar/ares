use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn admit_export_input(args: &DirectSliceArgs) -> bool {
    if let [input] = args.inputs.as_slice()
        && input.extension().and_then(|ext| ext.to_str()) == Some("3mf")
    {
        return true;
    }
    !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn reject_stdout_conflicts(
    destination: &Path,
    args: &DirectSliceArgs,
    _output: &Path,
) -> Result<(), CliFailure> {
    // OrcaSlicer.cpp:1453–1467 checks actions before transforms, before any input is read.
    if destination == Path::new("-")
        && let Some((_, flag)) = [
            (args.selection.is_some(), "slice"),
            (args.strict, "strict"),
            (args.convert_unit, "convert-unit"),
            (args.arrange.requested(), "arrange"),
        ]
        .into_iter()
        .find(|(present, _)| *present)
    {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            _output,
            format!("--export-settings - cannot be combined with --{flag}\n"),
        ));
    }
    Ok(())
}
