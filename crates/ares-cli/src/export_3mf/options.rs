use std::path::Path;

use crate::CliFailure;

pub(super) fn reject_unsupported(
    output: &Path,
    unsupported: &[(bool, &str)],
) -> Result<(), CliFailure> {
    if let Some((_, option)) = unsupported.iter().find(|(present, _)| *present) {
        return Err(unsupported_option(output, option));
    }
    Ok(())
}

pub(super) fn unsupported_option(output: &Path, option: &str) -> CliFailure {
    CliFailure::project_export(
        output,
        true,
        format!("unsupported 3MF export option {option}"),
    )
}
