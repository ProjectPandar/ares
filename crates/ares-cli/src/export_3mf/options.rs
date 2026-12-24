use std::path::Path;

use crate::CliFailure;

pub(super) fn unsupported_option(output: &Path, option: &str) -> CliFailure {
    CliFailure::project_export(
        output,
        true,
        format!("unsupported 3MF export option {option}"),
    )
}
