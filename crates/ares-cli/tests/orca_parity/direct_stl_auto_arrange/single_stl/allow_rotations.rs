use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{OrcaRunner, SNAPMAKER, root, run};
use crate::golden;

#[derive(Clone, Copy)]
enum Pose {
    Rotated,
    Unrotated,
    Input,
}

#[test]
fn allow_rotations_turns_the_asymmetric_stl_during_arrange() {
    compare("rotation-enabled", &["--allow-rotations"], Pose::Rotated);
}

#[test]
fn omitted_allow_rotations_keeps_the_stl_orientation() {
    compare("rotation-omitted", &[], Pose::Unrotated);
}

#[test]
fn explicit_false_keeps_the_stl_orientation() {
    compare(
        "rotation-disabled",
        &["--allow-rotations=0"],
        Pose::Unrotated,
    );
}

#[test]
fn arrange_zero_preserves_the_stl_input_pose() {
    compare("arrangement-disabled", &["--arrange", "0"], Pose::Input);
}

#[test]
fn allow_rotations_does_not_override_arrange_zero() {
    compare(
        "arrangement-disabled-with-rotation",
        &["--arrange", "0", "--allow-rotations"],
        Pose::Input,
    );
}

fn compare(name: &str, flags: &[&str], pose: Pose) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let presets = SNAPMAKER.stage(
        &root,
        "machine",
        (
            "printable_area",
            json!(["0.5x1", "170.5x1", "170.5x151", "0.5x151"]),
        ),
    );
    let model = root.join("notched-90.stl");
    fs::write(
        &model,
        include_bytes!("../../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(flags.iter().copied())
        .map(OsString::from)
        .chain(presets)
        .chain([model.into_os_string()])
        .collect();
    let native = slice(runner.bin(), &root, "native", &argv);
    let [[min_x, min_y], [max_x, max_y]] = outline_bounds(&native);
    match pose {
        Pose::Rotated => assert!(max_y - min_y > max_x - min_x, "{root:?}"),
        Pose::Unrotated => assert!(max_x - min_x > max_y - min_y, "{root:?}"),
        Pose::Input => assert_eq!(
            [[min_x, min_y], [max_x, max_y]],
            [[52.0, 60.0], [80.0, 72.0]]
        ),
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn slice(bin: &Path, root: &Path, side: &str, argv: &[OsString]) -> Vec<u8> {
    let output = run(bin, root, side, argv);
    let out = root.join(side).join("cwd/out");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{side} slice at {out:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{side} result at {out:?}");
    fs::read(out.join("plate_1.gcode")).unwrap()
}

fn outline_bounds(gcode: &[u8]) -> [[f64; 2]; 2] {
    let polygon = std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE "))
        .and_then(|line| line.split_once(" POLYGON="))
        .map(|(_, polygon)| polygon)
        .expect("object outline in G-code");
    let points: Vec<[f64; 2]> = serde_json::from_str(polygon).unwrap();
    let first = points[0];
    points
        .into_iter()
        .fold([first; 2], |[[lx, ly], [hx, hy]], [x, y]| {
            [[lx.min(x), ly.min(y)], [hx.max(x), hy.max(y)]]
        })
}
