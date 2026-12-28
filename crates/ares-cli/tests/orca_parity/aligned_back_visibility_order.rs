//! `SeamPlacer.cpp:183-217`: aligned_back adds its front-bias before the
//! per-ray f32 visibility decrements.

#[test]
fn aligned_back_visibility_bias_uses_native_float_order() {
    crate::runner::native_stream_case::check(
        (
            "aligned-back-visibility-order",
            &["GCode/SeamPlacer.cpp:159-217"],
        ),
        "scarf-aligned-back",
        include_bytes!(
            "../../../../tests/parity/aligned-back-visibility-order/scarf-aligned-back.3mf"
        ),
        "dd84fbf409c688aa3abf709228c0c4349cec463934742ae91cb433f083db3113",
        (false, |_, _| {}),
    );
}
