//! Belt-printer print objects apply the filament XY shrink compensation
//! (`PrintApply.cpp:193-218`, `Geometry.cpp:655-667`): `print_objects_from_model_object`
//! calls `get_matrix_with_applied_shrinkage_compensation(shrinkage_compensation)`.
//! Belt mode forces one PrintObject per instance but keeps the XY and Z
//! compensation. Ares applied only Z shrink to belt transforms, so the mesh
//! outline and the derived belt height were smaller by the XY factor.

#[test]
fn belt_printer_applies_xy_shrinkage_compensation() {
    let project = include_bytes!("../../../../tests/parity/todo846-belt-shrinkage/project.3mf");
    crate::runner::native_stream_case::check(
        (
            "todo846-belt-shrinkage",
            &[
                "PrintApply.cpp:193-218",
                "Geometry.cpp:655-667",
                "PrintApply.cpp:2006-2010",
            ],
        ),
        "project",
        project,
        "e49e53dd678d64526844688abb6613dfb82dff23d2399462f61edf41632379e3",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "; max_z_height: 119.53"),
                "native must carry the 1/0.99325 XY-compensated belt height"
            );
            assert!(
                reference.native.lines().any(|line| line == ";Z:102.707"),
                "native must carry the first non-empty belt layer Z"
            );
        }),
    );
}
