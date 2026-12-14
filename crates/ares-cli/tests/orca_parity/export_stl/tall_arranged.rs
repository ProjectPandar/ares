use super::plain_raw::compare_plain_route;
use super::raw_single_matrix::{Shape, cuboid, plain_3mf};

// The CLI arranges every printable instance whatever its height
// (OrcaSlicer.cpp:5691-5711) and CLI::export_models writes every model object
// (OrcaSlicer.cpp:8332-8370); the staged X1C printable_height is 250.
#[test]
fn cli_top_level_export_stl_arranged_object_too_tall_matches_native() {
    compare_one("arranged-tall-tower", &[], &tower(), None);
}

#[test]
fn cli_top_level_export_stl_convert_arranged_object_too_tall_matches_native() {
    compare_one(
        "convert-arranged-tall-tower",
        &["--convert-unit"],
        &tower(),
        None,
    );
}

#[test]
fn cli_top_level_export_stl_orient_arranged_mirrored_box_too_tall_matches_native() {
    compare_one(
        "orient-arranged-tall-mirrored-box",
        &["--orient", "1"],
        &cuboid([0.1, 0.2, 0.3], [260.3, 50.7, 20.9]),
        Some("-1 0 0 0 1 0 0 0 1 280 10 0"),
    );
}

fn compare_one(label: &str, route: &[&str], shape: &Shape, transform: Option<&str>) {
    compare_plain_route(
        label,
        &[("model.3mf", plain_3mf(&[("model", shape, transform)]))],
        (false, route),
        &["obj_1_model.stl"],
    );
}

fn tower() -> Shape {
    cuboid([0.0, 0.0, 0.0], [10.0, 10.0, 300.0])
}
