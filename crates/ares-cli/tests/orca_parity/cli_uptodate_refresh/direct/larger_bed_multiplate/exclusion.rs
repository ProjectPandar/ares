use std::fs;

use super::{
    OrcaRunner, Route, SAVED_AREA, assert_pose, forced_arrange::off_center_model,
    inner_wall_center, plate_config, selected_plate_gcode, slice_fixture,
};
use crate::golden::compare_ordered_bytes_generator_only;

#[test]
fn changed_exclusion_recenters_selected_saved_plate() {
    compare(
        "changed_exclusion_recenters_selected_saved_plate",
        Route::EqualExclusion { changed: true },
        [120.0, 120.0],
        [[135.0, 115.0], [340.0, 125.0]],
    );
}

#[test]
fn unchanged_exclusion_refresh_keeps_selected_saved_plate() {
    compare(
        "unchanged_exclusion_refresh_keeps_selected_saved_plate",
        Route::EqualExclusion { changed: false },
        [70.0, 75.0],
        [[15.0, 65.0], [220.0, 80.0]],
    );
}

#[test]
fn no_refresh_keeps_selected_saved_plate() {
    compare(
        "no_refresh_keeps_selected_saved_plate",
        Route::Saved,
        [70.0, 75.0],
        [[15.0, 65.0], [220.0, 80.0]],
    );
}

fn compare(case: &str, route: Route, expected_center: [f64; 2], expected_slots: [[f64; 2]; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let model = off_center_model();
    let exclusion = if matches!(route, Route::EqualExclusion { changed: true }) {
        "0x0,20x0,20x20,0x20"
    } else {
        "0x0"
    };
    let (native_dir, ares_dir) = slice_fixture(
        &runner,
        root,
        route,
        SAVED_AREA,
        (&["2", "--arrange", "0"], Some(model.as_bytes())),
    );
    let native = selected_plate_gcode(&native_dir);
    let ares = selected_plate_gcode(&ares_dir);
    let text = std::str::from_utf8(&native).unwrap();
    let (_, object) = text.split_once("; printing object cube10.stl ").unwrap();
    let [x, y] = inner_wall_center(object);
    let ([anchor_x, anchor_y], slots) = plate_config(text, &native_dir, &SAVED_AREA.join(","), 1);
    let [expected_x, expected_y] = expected_center;
    assert_pose(
        [[x, y, anchor_x, anchor_y]],
        [[
            expected_x,
            expected_y,
            expected_slots[0][1],
            expected_slots[1][1],
        ]],
        &native_dir,
    );
    assert_eq!(slots, expected_slots, "{native_dir:?}");
    assert_eq!(
        text.lines()
            .find_map(|line| line.strip_prefix("; bed_exclude_area = ")),
        Some(exclusion),
        "{native_dir:?}"
    );
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}
