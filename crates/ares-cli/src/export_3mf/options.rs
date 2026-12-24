use std::path::Path;

use crate::CliFailure;

pub(super) fn unsupported_option(output: &Path, option: &str) -> CliFailure {
    CliFailure::project_export(
        output,
        true,
        format!("unsupported 3MF export option {option}"),
    )
}

pub(super) fn is_unsupported_placement(detail: &str) -> bool {
    matches!(
        detail,
        "unsupported 3MF export option --orient" | "unsupported 3MF export option --arrange"
    )
}
