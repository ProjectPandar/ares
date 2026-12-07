use std::{ffi::OsString, fs, path::Path};

use super::{
    OrcaRunner, compare_ordered_bytes_generator_only,
    saved_force_arrange::{slice, stage},
    saved_scale::assert_native_geometry,
};
use crate::{
    artifacts,
    golden::{GeneratorKind, first_difference, normalize_one_generator_line},
    native_environment,
};

#[test]
fn z_quarter_turn_rotates_the_saved_plate_in_xy() {
    compare("z-90", Some(("--rotate", "90")), ([12.0, 28.0], 10));
}

#[test]
fn x_quarter_turn_rotates_the_saved_plate_in_yz() {
    compare("x-90", Some(("--rotate-x", "90")), ([28.0, 2.0], 35));
}

#[test]
fn y_quarter_turn_rotates_the_saved_plate_in_xz() {
    compare("y-90", Some(("--rotate-y", "90")), ([2.0, 12.0], 75));
}

#[test]
fn omitted_rotation_preserves_saved_plate_geometry() {
    compare("omitted", None, ([28.0, 12.0], 10));
}

#[test]
fn zero_z_rotation_matches_omission_for_the_saved_plate() {
    compare("z-0", Some(("--rotate", "0")), ([28.0, 12.0], 10));
}

#[test]
fn zero_x_rotation_matches_omission_for_the_saved_plate() {
    compare("x-0", Some(("--rotate-x", "0")), ([28.0, 12.0], 10));
}

#[test]
fn zero_y_rotation_matches_omission_for_the_saved_plate() {
    compare("y-0", Some(("--rotate-y", "0")), ([28.0, 12.0], 10));
}

fn slice_args(root: &Path, rotation: Option<(&str, &str)>) -> Vec<OsString> {
    ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(
            rotation
                .into_iter()
                .flat_map(|(flag, degrees)| [flag, degrees]),
        )
        .map(OsString::from)
        .chain([root.join("saved.3mf").into_os_string()])
        .collect()
}

fn compare(tag: &str, rotation: Option<(&str, &str)>, (extent, layers): ([f64; 2], usize)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate rotation Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-plate-rotation-{tag}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let argv = slice_args(&root, rotation);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    assert_native_geometry(&native, extent, layers, &root);
    if rotation.is_some_and(|(_, degrees)| degrees == "0") {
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
            panic!("Native zero rotation vs omitted at {root:?}: {difference}");
        }
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("Native vs Ares at {root:?}: {difference}"));
}
