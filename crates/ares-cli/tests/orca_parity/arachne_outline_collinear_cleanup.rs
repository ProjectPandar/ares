//! WallToolPaths.cpp:417-490,505-519 and linearAlg2D.hpp:48-72: Arachne removes
//! near-collinear outline vertices with skip-index state between passes.

use crate::runner::native_stream_case;

const UPSTREAM: (&str, &[&str]) = (
    "arachne-outline-collinear-cleanup",
    &[
        "PrintObjectSlice.cpp:1443-1444,1467-1485,1488-1500,1705-1736",
        "Arachne/WallToolPaths.cpp:417-490,505-519",
        "Arachne/utils/linearAlg2D.hpp:48-72",
    ],
);

const INPUT: &[u8] = include_bytes!(
    "../../../../tests/parity/pressure-equalizer-original-feedrate/coreone-plate.3mf"
);
const INPUT_SHA256: &str = "803ea2d86b60ef44db35daf1f4e225d7ee204fad6099270e8fbbbeeb37e35cb5";

#[test]
fn coreone_xy_contour_compensation_matches_elephant_foot_path() {
    native_stream_case::check_with_override(
        UPSTREAM,
        "coreone-xy-contour-0.5",
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options: &["--xy-contour-compensation", "0.5"],
            overrides: ares_core::ConfigOverrides::from_cli_json(
                br#"{"xy_contour_compensation":"0.5"}"#,
            )
            .unwrap(),
        },
    );
}

#[test]
fn coreone_xy_contour_compensation_matches_direct_path_without_elephant_foot() {
    native_stream_case::check_with_override(
        UPSTREAM,
        "coreone-xy-contour-0.5-no-elephant-foot",
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options: &[
                "--xy-contour-compensation",
                "0.5",
                "--elefant-foot-compensation",
                "0",
            ],
            overrides: ares_core::ConfigOverrides::from_cli_json(
                br#"{"xy_contour_compensation":"0.5","elefant_foot_compensation":"0"}"#,
            )
            .unwrap(),
        },
    );
}
