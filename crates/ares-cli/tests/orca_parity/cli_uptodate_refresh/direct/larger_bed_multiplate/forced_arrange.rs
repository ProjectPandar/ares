use std::{fs, io::Read};

use zip::ZipArchive;

use super::{OrcaRunner, Route, SOURCE, assert_selected_pose, expected_layout, slice_fixture};

#[test]
fn larger_bed_arranges_off_center_selected_plate_when_forced() {
    compare(
        "larger_bed_arranges_off_center_selected_plate_when_forced",
        Route::Larger,
        "1",
        [125.0, 120.0],
    );
}

#[test]
fn larger_bed_translates_off_center_selected_plate_without_arranging() {
    compare(
        "larger_bed_translates_off_center_selected_plate_without_arranging",
        Route::Larger,
        "0",
        [85.0, 85.0],
    );
}

#[test]
fn equal_bed_keeps_off_center_selected_plate_without_arranging() {
    compare(
        "equal_bed_keeps_off_center_selected_plate_without_arranging",
        Route::Equal,
        "0",
        [70.0, 75.0],
    );
}

fn compare(case: &str, route: Route, arrange: &str, center: [f64; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let (area, mut expected) = expected_layout(&route);
    expected[1][..2].copy_from_slice(&center);
    let model = off_center_model();
    let (native, ares) = slice_fixture(
        &runner,
        root,
        route,
        area,
        (&["2", "--arrange", arrange], Some(model.as_bytes())),
    );
    assert_selected_pose(&native, &ares, &area.join(","), expected);
}

pub(super) fn off_center_model() -> String {
    let mut archive = ZipArchive::new(std::io::Cursor::new(SOURCE)).unwrap();
    let mut model = String::new();
    archive
        .by_name("3D/3dmodel.model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    let saved = r#"transform="1 0 0 0 1 0 0 0 1 374 110 5""#;
    let off_center = r#"transform="1 0 0 0 1 0 0 0 1 334 75 5""#;
    assert_eq!(model.matches(saved).count(), 1);
    model.replacen(saved, off_center, 1)
}
