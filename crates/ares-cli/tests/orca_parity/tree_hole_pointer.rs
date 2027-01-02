//! `TreeSupport::draw_circles` (`TreeSupport.cpp:2770-2840`) stores hole
//! propagation state under `const Polygon*` keys into each area's
//! `std::vector<Polygon> holes`. Pushing a propagated hole reallocates the
//! vector, so keys for the holes it moved no longer match when the next layer
//! reads that area. Ares keyed the state by stable layer/area/hole indices,
//! keeping the moved holes' propagation state and following a different hole
//! chain down the tree support.

#[test]
fn tree_support_hole_propagation_follows_pointer_keys() {
    let project =
        include_bytes!("../../../../tests/parity/todo413-tree-hole-propagation/project.3mf");
    crate::runner::native_stream_case::check(
        (
            "todo413-tree-hole-propagation",
            &["TreeSupport.cpp:2770-2840"],
        ),
        "project",
        project,
        "33099a6af4754ede029e478436fb1b258800f83698d0060ebe73fc0dd9d43ab7",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X124.69 Y120.381 F18000"),
                "native first tree support hole seam travel"
            );
        }),
    );
}
