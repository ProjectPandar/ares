//! `GCode/SeamPlacer.cpp:524-533,687-710,739-961,965-980`: exact paint
//! ranges and marks are generated beside strong precise points, precise
//! polygons are normalized before clockwise loops are reversed, and weak
//! zones share the exact-interval middle refinement.

use crate::runner::native_stream_case;

#[test]
fn precise_seam_keeps_facet_paint_samples_before_override() {
    native_stream_case::check(
        (
            "precise-seam-paint-samples",
            &["GCode/SeamPlacer.cpp:739-961,965-980"],
        ),
        "strong-enforcer-paint",
        include_bytes!(
            "../../../../tests/parity/precise-seam-paint-order/strong-enforcer-paint.3mf"
        ),
        "26d1c5938a8bc8c0457f7f4777e8cf75fcd3b3180a4aa9925b3eea9ef3fcbccd",
        (false, |_, _| {}),
    );
}

#[test]
fn precise_polygon_normalizes_before_clockwise_reversal() {
    native_stream_case::check(
        (
            "precise-seam-normalize-order",
            &["GCode/SeamPlacer.cpp:524-533,687-710"],
        ),
        "clockwise-precise-loop",
        include_bytes!(
            "../../../../tests/parity/precise-seam-paint-order/clockwise-precise-loop.3mf"
        ),
        "a17dc354ed6b0d8c34099de047f203b29c1e493ee7f2aa72b7654a1fe1dc5e3a",
        (false, |_, _| {}),
    );
}

#[test]
fn weak_zones_use_exact_paint_interval_middles() {
    native_stream_case::check(
        (
            "precise-seam-weak-middles",
            &["GCode/SeamPlacer.cpp:882-962,944-952"],
        ),
        "weak-blocked-aligned",
        include_bytes!(
            "../../../../tests/parity/precise-seam-paint-order/weak-blocked-aligned.3mf"
        ),
        "64b192cf68771d8f81f21e567e593788261d11e37d85d419a8c122302f9854fc",
        (false, |_, _| {}),
    );
}
