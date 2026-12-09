use super::{Axis, fixture, matches_reference, native_slice, reference, witnesses};

#[test]
fn prints_y_axis_tree_strong_lower_support_layers() {
    compare("belt-y-tree-strong-lower-layers", Axis::Y, "tree_strong");
}

#[test]
fn prints_y_axis_tree_slim_lower_support_layers() {
    compare("belt-y-tree-slim-lower-layers", Axis::Y, "tree_slim");
}

#[test]
fn x_axis_tree_strong_control_remains_native() {
    compare("belt-x-tree-strong-lower-layers", Axis::X, "tree_strong");
}

#[test]
fn y_axis_grid_control_remains_native() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("belt-y-grid-lower-layers");
    let native = native_slice(&runner, &work, &fixture(Axis::Y, "0", &[]));
    witnesses(&native, &work);
    matches_reference(&native, &work);
}

fn compare(name: &str, axis: Axis, style: &str) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join(name);
    let settings = [
        ("brim_type", "no_brim"),
        ("raft_layers", "0"),
        ("support_type", "tree(auto)"),
        ("support_style", style),
        ("support_on_build_plate_only", "1"),
        ("independent_support_layer_height", "1"),
    ];
    let native = native_slice(&runner, &work, &fixture(axis, "0", &settings));
    witnesses(&native, &work);
    matches_reference(&native, &work);
}
