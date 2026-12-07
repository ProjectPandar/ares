use std::{ffi::OsString, fs, path::Path};

use super::{
    OrcaRunner, compare_ordered_bytes_generator_only,
    saved_force_arrange::{slice, stage},
};
use crate::{
    artifacts,
    golden::{GeneratorKind, first_difference, normalize_one_generator_line},
    native_environment,
};

#[test]
fn non_unit_scale_enlarges_saved_plate_volumes_without_moving_the_center() {
    compare("enlarged", Some("1.5"), ([42.0, 18.0], 12));
}

#[test]
fn unit_scale_keeps_the_omitted_scale_gcode_for_the_saved_plate() {
    compare("unit", Some("1"), ([28.0, 12.0], 10));
}

#[test]
fn omitted_scale_preserves_saved_plate_geometry() {
    compare("omitted", None, ([28.0, 12.0], 10));
}

fn slice_args(root: &Path, scale: Option<&str>) -> Vec<OsString> {
    ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(scale.into_iter().flat_map(|factor| ["--scale", factor]))
        .map(OsString::from)
        .chain([root.join("saved.3mf").into_os_string()])
        .collect()
}

fn compare(tag: &str, scale: Option<&str>, (extent, layers): ([f64; 2], usize)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate scale Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-plate-scale-{tag}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let argv = slice_args(&root, scale);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    assert_native_geometry(&native, extent, layers, &root);
    if scale == Some("1") {
        let omitted = slice(
            runner.bin(),
            &root,
            "native-omitted",
            &slice_args(&root, None),
        );
        let normalize = |gcode: &[u8]| {
            normalize_one_generator_line(gcode, GeneratorKind::Orca)
                .unwrap_or_else(|error| panic!("Native at {root:?}: {error}"))
        };
        if let Some(difference) = first_difference(&normalize(&omitted), &normalize(&native)) {
            panic!("Native unit vs omitted at {root:?}: {difference}");
        }
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("Native vs Ares at {root:?}: {difference}"));
}

pub(super) fn assert_native_geometry(
    gcode: &[u8],
    expected_extent: [f64; 2],
    layers: usize,
    root: &Path,
) {
    let gcode = std::str::from_utf8(gcode).unwrap();
    let outline = gcode
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched-90.stl_"))
        .and_then(|line| line.split_once(" CENTER=66,66 POLYGON="))
        .unwrap_or_else(|| panic!("Native at {root:?}: missing saved prism at (66,66)"));
    let points: Vec<[f64; 2]> = serde_json::from_str(outline.1).unwrap();
    let extent = std::array::from_fn(|axis| {
        let coordinates = || points.iter().map(|p| p[axis]);
        coordinates().fold(f64::NEG_INFINITY, f64::max)
            - coordinates().fold(f64::INFINITY, f64::min)
    });
    assert_eq!(extent, expected_extent, "Native extent at {root:?}");
    let layer_header = format!("; total layer number: {layers}");
    assert!(
        gcode.lines().any(|line| line == layer_header),
        "Native at {root:?}: expected {layers} layers"
    );
}
