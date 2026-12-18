use std::path::PathBuf;

use super::action_bool;

#[derive(clap::Args)]
pub(crate) struct ProjectActionArgs {
    /// Replace saved layer G-code events with those from a JSON file.
    #[arg(
        long,
        allow_hyphen_values = true,
        value_name = "FILE",
        requires = "selection"
    )]
    pub(crate) load_custom_gcodes: Option<PathBuf>,
    /// Skip custom G-code edits in a saved project.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set, value_parser = action_bool)]
    pub(crate) skip_modified_gcodes: bool,
    /// Check whether a saved project declares post-processing.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = true, action = clap::ArgAction::Set, value_parser = action_bool)]
    pub(crate) normative_check: bool,
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set, value_parser = action_bool)]
    pub(crate) downward_check: bool,
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) downward_settings: Option<String>,
}

impl ProjectActionArgs {
    pub(crate) fn has_downward_targets(&self) -> bool {
        self.downward_check
            && self
                .downward_settings
                .as_deref()
                .is_some_and(|paths| paths.split(';').any(|path| !path.is_empty()))
    }

    pub(crate) fn context<'a>(
        &self,
        context: ares_core::SlicerContext<'a>,
    ) -> ares_core::SlicerContext<'a> {
        context
            .with_normative_check(self.normative_check)
            .with_skip_modified_gcodes(self.skip_modified_gcodes)
    }
}
