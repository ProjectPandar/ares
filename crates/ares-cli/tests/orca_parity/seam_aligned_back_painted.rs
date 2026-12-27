//! `SeamPlacer.cpp:165-170,183-217`: aligned_back adds the front-bias before
//! the per-ray f32 visibility decrements, including painted multi-region objects.

use crate::runner::native_stream_case;

#[test]
fn aligned_back_painted_colour_visibility_bias_uses_native_float_order() {
    native_stream_case::check(
        (
            "seam-aligned-back-painted",
            &["GCode/SeamPlacer.cpp:165-170,183-217,2149-2167"],
        ),
        "support-cubic-painted",
        include_bytes!(
            "../../../../tests/parity/seam-aligned-back-painted/support-cubic-painted.3mf"
        ),
        "520676d8450b903b20d52cac14d4d3fae7cf0ef68b3955be6b84c7a8bc3a7a31",
        (false, |_, _| {}),
    );
}
