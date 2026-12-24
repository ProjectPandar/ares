//! Large-bed Clipper2 wrapper scale (ClipperUtils.cpp SCALED_EPSILON; AABBTreeIndirect.hpp:231-237).
use crate::runner::native_stream_case;

const SOURCE: (&str, &[&str]) = (
    "large-bed-clipper2-wrapper-scale",
    &[
        "ClipperUtils.cpp:720-785,975-993,1256-1257,1454,1571",
        "AABBTreeIndirect.hpp:231-237",
        "libslic3r.h:94-95,109",
    ],
);

#[test]
fn large_bed_printable_area_preserves_complete_output() {
    native_stream_case::check_with_override(
        SOURCE,
        "large-bed-3000",
        include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf"),
        "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814",
        native_stream_case::OverrideCase {
            options: &["--printable-area=0x0,3000x0,3000x3000,0x3000"],
            overrides: ares_core::ConfigOverrides::from_cli_json(
                br#"{"printable_area":["0x0,3000x0,3000x3000,0x3000"]}"#,
            )
            .unwrap(),
        },
    );
}

#[test]
fn default_bed_control_preserves_complete_output() {
    native_stream_case::check(
        SOURCE,
        "default-bed-control",
        include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf"),
        "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814",
        (false, |_, _| {}),
    );
}
