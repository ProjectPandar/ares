use crate::runner::native_stream_case;

const SOURCE: (&str, &[&str]) = (
    "belt-seam-collection-fallback",
    &[
        "GCode/SeamPlacer.cpp:474-543 extract_perimeter_polygons",
        "GCode/SeamPlacer.cpp:485 per-collection polygon count",
        "GCode/SeamPlacer.cpp:507-513 per-collection fallback",
    ],
);

const INPUT: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const INPUT_SHA256: &str = "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814";

#[test]
fn belt_aligned_seam_per_collection_fallback_matches_native() {
    check(
        "belt-aligned",
        &["--belt-printer=1"],
        br#"{"belt_printer":["1"]}"#,
    );
}

#[test]
fn belt_disabled_aligned_seam_control_matches_native() {
    check(
        "belt-disabled",
        &["--belt-printer=0"],
        br#"{"belt_printer":["0"]}"#,
    );
}

#[test]
fn belt_nearest_seam_control_matches_native() {
    check(
        "belt-nearest",
        &["--belt-printer=1", "--seam-position=nearest"],
        br#"{"belt_printer":["1"],"seam_position":["nearest"]}"#,
    );
}

fn check(label: &str, options: &[&str], overrides: &[u8]) {
    native_stream_case::check_with_override(
        SOURCE,
        label,
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options,
            overrides: ares_core::ConfigOverrides::from_cli_json(overrides).unwrap(),
        },
    );
}
