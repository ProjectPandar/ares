use std::{ffi::OsString, fs, path::Path};

use super::{OrcaRunner, artifacts, presets::SNAPMAKER, slice_plate_one};
use crate::{case_support::direct_stl_slice::square_stl, golden};

#[test]
fn omitted_arrange_moves_separate_stl_inputs() {
    compare("omitted", None);
}

#[test]
fn disabled_arrange_preserves_separate_stl_positions() {
    compare("disabled", Some("0"));
}

#[test]
fn forced_arrange_moves_separate_stl_inputs() {
    compare("forced", Some("1"));
}

#[test]
fn negative_arrange_value_uses_automatic_placement() {
    compare("negative", Some("-1"));
}

#[test]
fn positive_arrange_value_above_one_uses_automatic_placement() {
    compare("positive", Some("2"));
}

#[test]
fn fractional_arrange_value_uses_its_integer_prefix() {
    compare("fractional", Some("2.75"));
}

fn compare(case: &str, mode: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("direct STL arrangement mode Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-stl-arrange-mode-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let prism = root.join("notched.stl");
    fs::write(
        &prism,
        include_bytes!("../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    let cube = root.join("cube.stl");
    fs::write(&cube, square_stl([120.0, 100.0], 10.0, 10.0)).unwrap();
    let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(mode.into_iter().flat_map(|value| ["--arrange", value]))
        .map(OsString::from)
        .chain(SNAPMAKER.stock_args())
        .chain([prism.into_os_string(), cube.into_os_string()])
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice_plate_one(runner.bin(), &root, "native", &argv);
    let center = std::str::from_utf8(&native)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched.stl_"))
        .and_then(|line| line.split_once(" CENTER="))
        .and_then(|(_, geometry)| geometry.split_ascii_whitespace().next())
        .expect("notched prism center in G-code");
    assert_eq!(center == "66,66", mode == Some("0"), "{center} at {root:?}");
    let ares = slice_plate_one(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}
