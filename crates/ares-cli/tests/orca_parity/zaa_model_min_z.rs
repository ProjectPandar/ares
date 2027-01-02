//! `PrintObject::contour_z` (`PrintObject.cpp:888-903`) samples the mesh
//! transformed by the print object's first instance (`m_instances.front()`),
//! but takes `model_min_z` from `ModelObject::min_z()` (`Model.cpp:1657-1690`),
//! which always uses `this->instances.front()` of the whole object. With two
//! print objects from one model object whose stored instance transforms differ
//! (second copy rotated 90 degrees around X and not grounded), each print
//! object's contour height is normalised by the lower Z of copy 1. Ares used
//! the group's instance for both, shifting the second copy's ground level.

#[test]
fn zaa_contours_with_object_min_z_not_group_instance_min_z() {
    let project = include_bytes!("../../../../tests/parity/todo846-zaa-model-min-z/project.3mf");
    crate::runner::native_stream_case::check(
        (
            "todo846-zaa-model-min-z",
            &["Model.cpp:1657-1690", "PrintObject.cpp:888-903"],
        ),
        "project",
        project,
        "9b647e70b0b7e1092126710a4609e8d299039b2c6a2d4907deab11fd3aa0cbcf",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X267.363 Y221.568 E.12274"),
                "native first-copy contour motion"
            );
        }),
    );
}
