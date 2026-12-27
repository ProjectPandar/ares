//! `PrintConfig.cpp:10046-10073`: thumbnail dimensions in the normalized
//! `; thumbnails = ...` header use the reference six-significant-digit format.

#[test]
fn thumbnail_dimensions_use_reference_general_format() {
    crate::runner::native_stream_case::check(
        (
            "thumbnail-dimension-format",
            &[
                "PrintConfig.cpp:10046-10073",
                "GCode/Thumbnails.cpp:564-604",
            ],
        ),
        "combined",
        include_bytes!("../../../../tests/parity/thumbnail-dimension-format/combined.3mf"),
        "a9505b9d0925a400059cad3dffe4a6184f1c01eb79873809248e63b3b54e0111",
        (false, |_, _| {}),
    );
}
