//! `Extruder.hpp:48` and `GCodeWriter.cpp:733-737`: `reset_e` clears the
//! template-visible `m_E` alongside the shared head E slot.

#[test]
fn reset_e_clears_template_assigned_private_e() {
    crate::runner::native_stream_case::check(
        (
            "reset-e-private",
            &[
                "GCodeWriter.cpp:726-745",
                "Extruder.hpp:44-48",
                "GCode.cpp:5402-5407,11376-11380",
            ],
        ),
        "layer-template",
        include_bytes!("../../../../tests/parity/reset-e-private/layer-template.3mf"),
        "e128b9511c28e08ee62e6542c87c0ada3b606d4b4ac413a33107de9c9b731bbe",
        (false, |_, _| {}),
    );
}
