use std::{ffi::OsString, fs, path::Path, process::Output};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::{gcode, run},
    direct_stl_slice::{inventory, square_stl},
};
use crate::{artifacts, runner::OrcaRunner};

use super::presets::{CONSTRUCT, KOBRA_02, KOBRA_04, KOBRA_06, KOBRA_08, Presets, SNAPMAKER};

#[path = "single_stl/allow_rotations.rs"]
mod allow_rotations;

const UNARRANGED: &str = "No object is fully inside the print volume. Arrange ran without rotations. If an object only fits the bed when rotated, pass --allow-rotations. Otherwise the plate is empty or an object is larger than the printable area or height.";
const NO_OBJECTS: &str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";

macro_rules! rejects_unplaced_cube {
    ($($name:ident: ($presets:ident, $arrange:expr);)+) => {
        $(
            #[test]
            fn $name() {
                reject(stringify!($name), $presets, $arrange);
            }
        )+
    };
}

rejects_unplaced_cube! {
    kobra_02_default_arrange_rejects_the_unplaced_outside_cube: (KOBRA_02, None);
    kobra_04_default_arrange_rejects_the_unplaced_outside_cube: (KOBRA_04, None);
    kobra_06_default_arrange_rejects_the_unplaced_outside_cube: (KOBRA_06, None);
    kobra_08_default_arrange_rejects_the_unplaced_outside_cube: (KOBRA_08, None);
    kobra_02_forced_arrange_rejects_the_unplaced_outside_cube: (KOBRA_02, Some("1"));
}

// v2.5.5 arranges this cube on Construct 1's 225x260 bed (profile
// printable_area; OrcaSlicer.cpp:6625 refuses only when no object fits).
#[test]
fn construct_default_arrange_accepts_the_unplaced_outside_cube() {
    accept_unplaced_cube("construct-default-arrange", CONSTRUCT, None);
}

#[test]
fn construct_forced_arrange_accepts_the_unplaced_outside_cube() {
    accept_unplaced_cube("construct-forced-arrange", CONSTRUCT, Some("1"));
}

fn accept_unplaced_cube(name: &str, presets: Presets, arrange: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let args = presets.stage(&root, "process", ("enable_prime_tower", json!("0")));
    let cube = root.join("cube20.stl");
    fs::write(&cube, square_stl([-10.0, -10.0], 20.0, 20.0)).unwrap();
    let (native, ares) = successful_pair(&runner, &root, &args, &cube, arrange);
    assert_eq!(native, ares, "{name}: {root:?}");
}

fn reject(name: &str, presets: Presets, arrange: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let args = presets.stage(&root, "process", ("enable_prime_tower", json!("0")));
    let cube = root.join("cube20.stl");
    fs::write(&cube, square_stl([-10.0, -10.0], 20.0, 20.0)).unwrap();
    let (native, ares) = run_pair(&runner, &root, &args, &cube, arrange);
    let stderr = format!("plate 1: {UNARRANGED}\n");
    for (engine, output) in [("native", native), ("ares", ares)] {
        assert_rejected(&root, engine, &output, UNARRANGED, &stderr);
    }
}

#[test]
fn kobra_02_slices_the_unplaced_cube_at_its_existing_inside_pose() {
    preserves_centered_cube("kobra_02_keeps_inside_pose", KOBRA_02, [117.5, 117.5]);
}

#[test]
fn construct_slices_the_unplaced_cube_at_its_existing_inside_pose() {
    preserves_centered_cube("construct_keeps_inside_pose", CONSTRUCT, [102.5, 120.0]);
}

fn preserves_centered_cube(name: &str, presets: Presets, min_xy: [f32; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let args = presets.stage(&root, "process", ("enable_prime_tower", json!("0")));
    let cube = root.join("cube20.stl");
    fs::write(&cube, square_stl(min_xy, 20.0, 20.0)).unwrap();
    let reference = successful_pair(&runner, &root.join("skip-arrange"), &args, &cube, Some("0"));
    for (name, arrange) in [("default-arrange", None), ("force-arrange", Some("1"))] {
        let mode = root.join(name);
        let (native, ares) = successful_pair(&runner, &mode, &args, &cube, arrange);
        assert!(native == reference.0, "Native moved the cube at {mode:?}");
        assert!(ares == reference.1, "Ares moved the cube at {mode:?}");
    }
}

#[test]
fn forced_arrange_moves_an_outside_cube_to_the_preferred_bed_position() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("moves_outside_cube_to_preferred_bed_position");
    let args = SNAPMAKER.stage(&root, "machine", ("best_object_pos", json!("0.25x0.5")));
    let cube = root.join("offset-cube.stl");
    fs::write(&cube, square_stl([-5.0, -5.0], 10.0, 10.0)).unwrap();
    let skipped = root.join("skip-arrange");
    let (native, ares) = run_pair(&runner, &skipped, &args, &cube, Some("0"));
    for (engine, output) in [("native", native), ("ares", ares)] {
        assert_rejected(&skipped, engine, &output, NO_OBJECTS, "");
    }
    let forced = root.join("force-arrange");
    let (native, ares) = successful_pair(&runner, &forced, &args, &cube, Some("1"));
    assert_ne!(
        object_center(&native),
        "135.5,136",
        "bed midpoint at {forced:?}"
    );
    assert_eq!(
        object_center(&ares),
        object_center(&native),
        "arranged object's G-code center at {forced:?}"
    );
    assert!(native == ares, "G-code differs at {forced:?}");
}

fn object_center(gcode: &[u8]) -> &str {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE "))
        .and_then(|line| line.split_once(" CENTER="))
        .and_then(|(_, rest)| rest.split_ascii_whitespace().next())
        .expect("object's XY center in G-code")
}

fn root(name: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("single-stl-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn run_pair(
    runner: &OrcaRunner,
    root: &Path,
    preset_args: &[OsString],
    cube: &Path,
    arrange: Option<&str>,
) -> (Output, Output) {
    fs::create_dir_all(root).unwrap();
    let mut argv = Vec::new();
    if let Some(mode) = arrange {
        argv.extend(["--arrange", mode].map(OsString::from));
    }
    argv.extend(["--slice", "1", "--outputdir", "out"].map(OsString::from));
    argv.extend_from_slice(preset_args);
    argv.push(cube.into());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    (
        run(runner.bin(), root, "native", &argv),
        run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv),
    )
}

fn assert_rejected(root: &Path, engine: &str, output: &Output, reason: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(206), "{engine} exit at {root:?}");
    let out = root.join(engine).join("cwd/out");
    assert_eq!(inventory(&out), ["result.json"], "{engine} at {root:?}");
    let result = report(&out);
    assert_eq!(result["return_code"], -50, "{engine} at {root:?}");
    assert_eq!(result["plate_index"], 1, "{engine} at {root:?}");
    assert_eq!(result["error_string"], reason, "{engine} at {root:?}");
    assert_eq!(output.stderr, stderr.as_bytes(), "{engine} at {root:?}");
}

fn successful_pair(
    runner: &OrcaRunner,
    root: &Path,
    preset_args: &[OsString],
    cube: &Path,
    arrange: Option<&str>,
) -> (Vec<u8>, Vec<u8>) {
    let (native, ares) = run_pair(runner, root, preset_args, cube, arrange);
    let read = |engine: &str, output: &Output| {
        assert_eq!(output.status.code(), Some(0), "{engine} exit at {root:?}");
        let cwd = root.join(engine).join("cwd");
        let out = cwd.join("out");
        assert_eq!(
            inventory(&out),
            ["plate_1.gcode", "result.json"],
            "{engine} at {root:?}"
        );
        assert_eq!(report(&out)["return_code"], 0, "{engine} at {root:?}");
        let gcode = gcode(&cwd);
        assert!(!gcode.is_empty(), "empty {engine} G-code at {root:?}");
        gcode
    };
    (read("native", &native), read("ares", &ares))
}

fn report(dir: &Path) -> Value {
    serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap()
}
