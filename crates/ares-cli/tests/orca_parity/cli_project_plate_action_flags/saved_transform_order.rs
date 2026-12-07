use std::{ffi::OsString, fs, path::Path};

use super::{
    OrcaRunner, compare_ordered_bytes_generator_only,
    saved_force_arrange::{slice, stage},
};
use crate::{artifacts, native_environment};

#[test]
fn scale_then_rotate_recenters_the_scaled_volumes() {
    compare(
        "scale-then-rotate",
        &["--scale", "1.5", "--rotate", "45"],
        "66,66",
        12,
    );
}

#[test]
fn rotate_then_scale_retains_the_unscaled_recenter_offset() {
    compare(
        "rotate-then-scale",
        &["--rotate", "45", "--scale", "1.5"],
        "67.0607,66",
        12,
    );
}

#[test]
fn rotate_only_recenters_the_unscaled_volumes() {
    compare("rotate-only", &["--rotate", "45"], "66,66", 10);
}

fn compare(tag: &str, options: &[&str], center: &str, layers: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate transform order Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-plate-transform-order-{tag}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let argv: Vec<OsString> = options
        .iter()
        .copied()
        .chain(["--slice", "1", "--outputdir", "out"])
        .map(OsString::from)
        .chain([root.join("saved.3mf").into_os_string()])
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    let gcode = std::str::from_utf8(&native).unwrap();
    let actual_center = gcode
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched-90.stl_"))
        .and_then(|line| line.split_once(" CENTER="))
        .and_then(|(_, tail)| tail.split_ascii_whitespace().next());
    assert_eq!(actual_center, Some(center), "Native center at {root:?}");
    let layer_header = format!("; total layer number: {layers}");
    assert!(
        gcode.lines().any(|line| line == layer_header),
        "Native layers at {root:?}"
    );

    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("Native vs Ares at {root:?}: {difference}"));
}
