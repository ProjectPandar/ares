//! `SpiralVase.hpp:24-30` seeds the reader with `z_offset`; `SpiralVase.cpp:91-172`
//! therefore ramps the first spiral layer from `z_offset` rather than zero.

#[test]
fn spiral_reader_seeds_z_offset_before_first_layer() {
    crate::runner::native_stream_case::check(
        (
            "spiral-reader-z-offset",
            &["GCode/SpiralVase.hpp:24-30", "GCode/SpiralVase.cpp:84-172"],
        ),
        "z-offset",
        include_bytes!("../../../../tests/parity/spiral-reader-z-offset/z-offset.3mf"),
        "018fa904391e66935112dc37adcd33f41cf22d9521426690a2295adc6608791f",
        (false, |_, _| {}),
    );
}
