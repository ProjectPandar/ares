use ares_core::{Placement, SliceError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ArrangeMode {
    Disable,
    Force,
    Auto,
}

// Config.hpp:1040–1050 rejects failed int extraction; Config.cpp:1910–1917
// propagates it as an invalid CLI option value.
fn parse_cli_int(value: &str) -> Option<i32> {
    let value = value.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r'));
    let bytes = value.as_bytes();
    let digits_start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let end = digits_start
        + bytes[digits_start..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
    value[..end].parse().ok()
}

fn parse_mode(value: &str) -> Result<ArrangeMode, &'static str> {
    // OrcaSlicer.cpp:5051–5066 leaves the arrangement decision untouched in Auto.
    match parse_cli_int(value) {
        Some(0) => Ok(ArrangeMode::Disable),
        Some(1) => Ok(ArrangeMode::Force),
        Some(_) => Ok(ArrangeMode::Auto),
        None => Err("expected a signed 32-bit integer prefix"),
    }
}

#[derive(clap::Args)]
pub(crate) struct DirectArrangeArgs {
    /// Arrangement: 0 disables, 1 forces, other integer values use the default behavior.
    #[arg(long, allow_hyphen_values = true, value_parser = parse_mode)]
    arrange: Option<ArrangeMode>,
    /// Allow rotation when arranging STL inputs with loaded presets.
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
    /// Avoid the extrusion calibration region when arranging.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false,
        overrides_with = "avoid_extrusion_cali_region",
        value_parser = crate::args::action_bool,
    )]
    pub(crate) avoid_extrusion_cali_region: bool,
    /// Allow different filament colors on one plate when arranging.
    #[arg(
        long,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        action = clap::ArgAction::Set,
        overrides_with = "allow_multicolor_oneplate",
        value_parser = crate::args::action_bool,
    )]
    pub(crate) allow_multicolor_oneplate: Option<bool>,
}

impl DirectArrangeArgs {
    /// `OrcaSlicer.cpp:6013,6565` name the missing rotations when the arrange ran without them.
    pub(super) fn empty_volume(&self, error: SliceError) -> SliceError {
        match error {
            SliceError::EmptyVolumeBeforeApply if !self.disabled() && !self.allow_rotations => {
                SliceError::EmptyVolumeAfterUnrotatedArrange { plate_index: 1 }
            }
            error => error,
        }
    }

    pub(crate) fn requested(&self) -> bool {
        self.arrange.is_some()
    }

    pub(crate) fn cli_value(&self) -> Option<i32> {
        self.arrange.map(|mode| match mode {
            ArrangeMode::Disable => 0,
            ArrangeMode::Force => 1,
            ArrangeMode::Auto => 2,
        })
    }

    pub(crate) fn disabled(&self) -> bool {
        self.arrange == Some(ArrangeMode::Disable)
    }

    pub(crate) fn forced(&self) -> bool {
        self.arrange == Some(ArrangeMode::Force)
    }

    pub(crate) fn core_mode(&self) -> ares_core::CliArrangeMode {
        if self.disabled() {
            ares_core::CliArrangeMode::Disable
        } else if self.forced() {
            ares_core::CliArrangeMode::Force
        } else {
            ares_core::CliArrangeMode::Auto
        }
    }

    pub(super) fn placement(&self, use_cli_arranger: bool) -> Placement {
        if self.disabled() {
            Placement::None
        } else if use_cli_arranger {
            Placement::Arrange
        } else {
            Placement::Center
        }
    }
}
