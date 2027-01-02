//! Z contouring samples the raw model instance mesh
//! (`PrintObject.cpp:894-904`): `raw_mesh()` transformed only by the model
//! instance transformation and the XY centre offset. The filament XY shrink
//! compensation belongs to the print-object slicing transform
//! (`PrintApply.cpp:193-218`), not to this contour height probe. Ares fed the
//! shrink-compensated `group.transform` into `contour_z::IndexedMesh`, moving
//! every query point on the mesh surface and inserting extra contour points.

#[test]
fn zaa_contouring_uses_unshrunk_instance_mesh() {
    let project = include_bytes!("../../../../tests/parity/todo846-zaa-shrink-contour/project.3mf");
    crate::runner::native_stream_case::check(
        (
            "todo846-zaa-shrink-contour",
            &[
                "PrintObject.cpp:894-904",
                "PrintApply.cpp:193-218",
                "ContourZ.cpp:44-159",
            ],
        ),
        "project",
        project,
        "83ca07f7443c94678abd053e1899b8343b6994e27a3e2d5599ff59c44d2dfe01",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X260.112 Y229.7 F15000"),
                "native outer-wall start on the ZAA layer"
            );
        }),
    );
}
