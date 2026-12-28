//! PressureEqualizer.cpp:154-158: previous/current layer windows count lines
//! from the G-code stream, which contains no Ares part-fan marker.

use crate::runner::{
    OrcaRunner,
    native_api_cli::{NativeCase, sha},
};

const INPUT: &[u8] = include_bytes!(
    "../../../../tests/parity/pressure-equalizer-real-geometry/pe-high-precision.3mf"
);
const INPUT_SHA: &str = "6f878d93e2bf23408e219a2466fad2575a2157717c3428fd9fb00b8947ae3088";

#[test]
fn pressure_equalizer_curved_geometry_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(INPUT), INPUT_SHA);
    let case = NativeCase::slice(&runner, INPUT, "pressure-equalizer-real-geometry-");
    assert!(
        case.native
            .contains("G1 F2220\nG1 X112.0063 Y99.8133 E.050462")
    );
    let _ = case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 27, 0, 0, 0,
    ));
}
