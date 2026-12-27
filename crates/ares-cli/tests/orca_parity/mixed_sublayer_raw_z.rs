//! `GCode.cpp:8123-8129`: mixed sub-layer groups restore raw `print_z`.

use serde_json::json;

use super::filament_printer_option_fixture::compare_edited;

const GRADIENT: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/painted-gradient.3mf");

#[test]
fn mixed_sublayer_z_offset_and_lift_match_native() {
    for (label, edits) in [
        ("offset-1", vec![("z_offset", json!("1"))]),
        ("offset-neg", vec![("z_offset", json!("-0.05"))]),
        (
            "offset-1-hop",
            vec![("z_offset", json!("1")), ("z_hop", json!(["0.8", "0.8"]))],
        ),
        ("offset-0", vec![("z_offset", json!("0"))]),
    ] {
        compare_edited(
            &format!("mixed-sublayer-z-{label}-"),
            GRADIENT,
            edits.as_slice(),
        );
    }
}
