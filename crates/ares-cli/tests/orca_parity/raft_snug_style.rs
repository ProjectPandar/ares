//! Support/SupportMaterial.cpp:701-702,728,715-738,923-936: snug raft
//! contact polygons use closing + smooth_outward, not the grid rasterizer.

use crate::runner::native_stream_case;

const UPSTREAM: (&str, &[&str]) = (
    "raft-snug-style",
    &[
        "Support/SupportMaterial.cpp:701-702,728,715-738,923-936",
        "Support/SupportCommon.cpp:449-456,474-516",
        "Slicing.cpp:204-235",
    ],
);

const INPUT: &[u8] = include_bytes!("../../../../tests/parity/raft-snug-style/coreone-plate.3mf");
const INPUT_SHA256: &str = "803ea2d86b60ef44db35daf1f4e225d7ee204fad6099270e8fbbbeeb37e35cb5";

fn check_raft(raft_layers: &str, label: &str) {
    let json = format!(r#"{{"raft_layers":"{raft_layers}"}}"#);
    native_stream_case::check_with_override(
        UPSTREAM,
        label,
        INPUT,
        INPUT_SHA256,
        native_stream_case::OverrideCase {
            options: &["--raft-layers", raft_layers],
            overrides: ares_core::ConfigOverrides::from_cli_json(json.as_bytes()).unwrap(),
        },
    );
}

#[test]
fn coreone_raft_50_uses_snug_style() {
    check_raft("50", "coreone-raft-50");
}

#[test]
fn coreone_raft_3_control_uses_snug_style() {
    check_raft("3", "coreone-raft-3");
}
