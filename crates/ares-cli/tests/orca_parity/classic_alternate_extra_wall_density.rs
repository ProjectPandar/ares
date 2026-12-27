//! `PerimeterGenerator.cpp:1545-1548,2704-2706`: alternate_extra_wall tests
//! the int-truncated sparse_infill_density.

#[test]
fn classic_alternate_extra_wall_truncates_sparse_density() {
    crate::runner::native_stream_case::check(
        (
            "classic-alternate-extra-wall-density",
            &["PerimeterGenerator.cpp:1545-1548,2704-2706"],
        ),
        "half-percent",
        include_bytes!(
            "../../../../tests/parity/classic-alternate-extra-wall-density/half-percent.3mf"
        ),
        "91f4ea1afa2d2c86f1a48646fc8927813285c60331fc65d4c2c31f0c1f941fa5",
        (false, |_, _| {}),
    );
}
