use std::fs;

use super::{
    OrcaRunner, Route, SAVED_AREA, forced_arrange::off_center_model, inner_wall_center,
    selected_plate_gcode, slice_fixture,
};
use crate::golden::compare_ordered_bytes_generator_only;

#[test]
fn replacement_presets_arrange_selected_plate_when_forced() {
    compare(
        "replacement_presets_arrange_selected_plate_when_forced",
        &["2", "--arrange", "1"],
        [110.0, 110.0],
    );
}

#[test]
fn replacement_presets_keep_selected_plate_when_arrange_is_omitted() {
    compare(
        "replacement_presets_keep_selected_plate_when_arrange_is_omitted",
        &["2"],
        [70.0, 75.0],
    );
}

#[test]
fn replacement_presets_keep_selected_plate_when_arrange_is_disabled() {
    compare(
        "replacement_presets_keep_selected_plate_when_arrange_is_disabled",
        &["2", "--arrange", "0"],
        [70.0, 75.0],
    );
}

fn compare(case: &str, slice_args: &[&str], expected_center: [f64; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let model = off_center_model();
    let (native, ares) = slice_fixture(
        &runner,
        root,
        Route::Replacement,
        SAVED_AREA,
        (slice_args, Some(model.as_bytes())),
    );
    let native = selected_plate_gcode(&native);
    let ares = selected_plate_gcode(&ares);
    let (_, object) = std::str::from_utf8(&native)
        .unwrap()
        .split_once("; printing object cube10.stl ")
        .unwrap();
    let center = inner_wall_center(object);
    assert!(
        center
            .into_iter()
            .zip(expected_center)
            .all(|(actual, expected)| (actual - expected).abs() <= 0.001),
        "Native selected plate center {center:?}, expected {expected_center:?} at {root:?}"
    );
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}
