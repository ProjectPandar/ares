//! `SeamPlacer.cpp:374-381,739-961` and `AABBTreeIndirect.hpp:480-526,827-854`:
//! painted proximity must use the closest point on the triangle, including at
//! variable layer heights where a painted face lies on the search radius.

use crate::runner::native_stream_case;

#[test]
fn variable_layer_height_painted_seam_proximity_matches_native() {
    native_stream_case::check(
        (
            "seam-variable-layer-paint",
            &[
                "GCode/SeamPlacer.cpp:374-381,739-961",
                "AABBTreeIndirect.hpp:480-526,827-854",
            ],
        ),
        "adaptive-cubic-variable-layer-painted",
        include_bytes!(
            "../../../../tests/parity/seam-variable-layer-paint/adaptive-cubic-variable-layer-painted.3mf"
        ),
        "4caa19e3bbc211be1e6c34553934ae37536a93578e97c0562346aebfbbe83e85",
        (false, |_, _| {}),
    );
}
