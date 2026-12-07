use ares_core::Placement;

#[derive(clap::Args)]
pub(crate) struct DirectArrangeArgs {
    /// Preserve loaded STL positions (0) or arrange them (1, the default).
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=1))]
    pub(crate) arrange: Option<u8>,
    /// Allow rotation when arranging a single STL with loaded presets.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false,
        overrides_with = "allow_rotations",
        value_parser = crate::args::action_bool,
    )]
    pub(crate) allow_rotations: bool,
    /// Override Y-axis alignment when arranging separate STL inputs with loaded presets.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        overrides_with = "align_to_y_axis",
        value_parser = crate::args::action_bool,
    )]
    pub(crate) align_to_y_axis: Option<bool>,
}

impl DirectArrangeArgs {
    pub(super) fn requested(&self) -> bool {
        self.arrange.is_some()
    }

    pub(crate) fn forced(&self) -> bool {
        self.arrange == Some(1)
    }

    pub(super) fn placement(&self, use_cli_arranger: bool) -> Placement {
        if self.arrange == Some(0) {
            Placement::None
        } else if use_cli_arranger {
            Placement::Arrange
        } else {
            Placement::Center
        }
    }
}
