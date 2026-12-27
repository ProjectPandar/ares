//! `Fill/Fill.cpp:84-133`: the meta rotation-template window compares
//! absolute Z (`slice_z + object_print_z_min`); with a raft the missing offset
//! also changes layer time and cooling slowdown.

#[test]
fn infill_rotation_template_with_raft_and_support_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "infill-rotation-template-raft",
            &[
                "Fill/Fill.cpp:84-133",
                "Fill/Fill.cpp:1037-1055",
                "PrintObjectSlice.cpp:82-105",
            ],
        ),
        "raft-support",
        include_bytes!("../../../../tests/parity/meta-space-rotation-raft/raft-support.3mf"),
        "ef01b2a4864f55b0493a9c7a6e81042edead753c2f96785c7ac67fd8053e9ac6",
        (false, |_, _| {}),
    );
}
