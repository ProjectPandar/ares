use std::{collections::BTreeSet, fs, path::Path};

use serde_json::Value;

use super::{
    OrcaRunner, PLATES, Route, check_outputs, expected_layout, forced_arrange::off_center_model,
    inner_wall_center, plate_config, slice_fixture,
};

#[test]
fn larger_bed_packs_both_saved_plates_when_forced() {
    compare(
        "larger_bed_packs_both_saved_plates_when_forced",
        Route::Larger,
        "1",
        &[&[[125.0, 114.0], [125.0, 126.0]]],
    );
}

#[test]
fn larger_bed_translates_both_saved_plates_without_arranging() {
    compare(
        "larger_bed_translates_both_saved_plates_without_arranging",
        Route::Larger,
        "0",
        &[&[[125.0, 120.0]], &[[85.0, 85.0]]],
    );
}

#[test]
fn saved_bed_keeps_both_plates_without_arranging() {
    compare(
        "saved_bed_keeps_both_plates_without_arranging",
        Route::Saved,
        "0",
        &[&[[110.0, 110.0]], &[[70.0, 75.0]]],
    );
}

fn compare(case: &str, route: Route, arrange: &str, centers: &[&[[f64; 2]]]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let (area, poses) = expected_layout(&route);
    let slots = [poses.map(|pose| pose[2]), poses.map(|pose| pose[3])];
    let model = off_center_model();
    let (native, ares) = slice_fixture(
        &runner,
        root,
        route,
        area,
        (&["0", "--arrange", arrange], Some(model.as_bytes())),
    );
    let area = area.join(",");
    assert_layout(&native, &area, centers, slots);
    assert_layout(&ares, &area, centers, slots);
}

fn assert_layout(directory: &Path, area: &str, centers: &[&[[f64; 2]]], slots: [[f64; 2]; 2]) {
    let plates = &PLATES[..centers.len()];
    let out = check_outputs(directory, plates);
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["plate_index"], 0, "{directory:?}");
    for (plate, (name, expected)) in plates.iter().zip(centers).enumerate() {
        let path = out.join(name);
        let gcode = fs::read_to_string(&path).unwrap();
        let (_, observed_slots) = plate_config(&gcode, &path, area, plate);
        assert_eq!(
            observed_slots, slots,
            "{path:?}: full stored anchor vectors"
        );
        let observed = object_centers(&gcode);
        assert_eq!(observed.len(), expected.len(), "{path:?}: object count");
        assert!(
            observed
                .iter()
                .flatten()
                .zip(expected.iter().flatten())
                .all(|(actual, expected)| (actual - expected).abs() <= 0.001),
            "{path:?}: object centers {observed:?}, expected {expected:?}"
        );
    }
}

fn object_centers(gcode: &str) -> Vec<[f64; 2]> {
    let mut seen = BTreeSet::new();
    let mut centers = Vec::new();
    for object in gcode.split("; printing object cube10.stl ").skip(1) {
        let (identity, body) = object.split_once('\n').unwrap();
        if seen.insert(identity) {
            let (object, _) = body.split_once("; stop printing object ").unwrap();
            centers.push(inner_wall_center(object));
        }
    }
    centers.sort_by(|[ax, ay], [bx, by]| ax.total_cmp(bx).then_with(|| ay.total_cmp(by)));
    centers
}
