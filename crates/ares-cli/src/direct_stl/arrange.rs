use ares_core::Placement;

#[derive(clap::Args)]
pub(crate) struct DirectArrangeArgs {
    /// Preserve loaded STL positions (0) or arrange them (1, the default).
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=1))]
    pub(crate) arrange: Option<u8>,
}

impl DirectArrangeArgs {
    pub(super) fn requested(&self) -> bool {
        self.arrange.is_some()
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
