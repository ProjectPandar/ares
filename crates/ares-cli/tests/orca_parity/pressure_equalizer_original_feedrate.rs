//! PressureEqualizer.cpp:523-526,533,576: the accel-then-decel split uses the
//! pre-rewrite feed rate.

use crate::runner::native_stream_case;

const UPSTREAM: (&str, &[&str]) = (
    "pressure-equalizer-original-feedrate",
    &["GCode/PressureEqualizer.cpp:523-526,533,576,579-616"],
);

const INPUT: &[u8] = include_bytes!(
    "../../../../tests/parity/pressure-equalizer-original-feedrate/coreone-plate.3mf"
);
const INPUT_SHA256: &str = "803ea2d86b60ef44db35daf1f4e225d7ee204fad6099270e8fbbbeeb37e35cb5";

#[test]
fn coreone_split_uses_original_feedrate() {
    native_stream_case::check_with_override(
        UPSTREAM,
        "coreone-plate",
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options: &["--max-volumetric-extrusion-rate-slope", "0.5"],
            overrides: ares_core::ConfigOverrides::from_cli_json(
                br#"{"max_volumetric_extrusion_rate_slope":"0.5"}"#,
            )
            .unwrap(),
        },
    );
}
