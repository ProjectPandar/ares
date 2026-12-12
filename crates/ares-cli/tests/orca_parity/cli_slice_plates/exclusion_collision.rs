//! Bed-exclusion collision admission (`Print.cpp:1625` layered,
//! `colliding_bed_exclusion`): Native refuses poses inside the X1C
//! exclusion area `[0,0]-[18,28]` with exit 192 / `return_code` -64.

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::plain_slice::plain_3mf;
use crate::{
    artifacts,
    case_support::cli_no_check::run,
    load_settings_cli::{banner_normalized, preset_files},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[test]
fn plain_inside_exclusion_arrange_zero_refused_like_native() {
    verify_refused(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::Stock,
    );
}

#[test]
fn stl_inside_exclusion_arrange_zero_refused_like_native() {
    verify_refused(&cube_stl(), "cube10.stl", Preset::Stock);
}

fn cube_stl() -> Vec<u8> {
    let vertices = [
        [0.0_f32, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [0.0, 10.0, 10.0],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(12_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}

#[test]
fn plain_partial_overlap_exclusion_arrange_zero_refused_like_native() {
    verify_refused(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (15, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::Stock,
    );
}

#[test]
fn plain_second_object_collides_names_second_like_native() {
    verify_refused(
        &plain_3mf(
            &[
                (1, "faraway", (10, 10, 10), (50, 60, 0)),
                (2, "insidecube", (10, 10, 10), (0, 0, 0)),
            ],
            &[(1, None), (2, None)],
        ),
        "plain.3mf",
        Preset::Stock,
    );
}

#[test]
fn collision_volume_every_extruder_refused_like_native() {
    verify_refused(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::CollisionVolumesAuto,
    );
}

#[test]
fn collision_volume_for_extruder_refused_like_native() {
    verify_refused(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::CollisionVolumesNonBbl,
    );
}

#[test]
fn plain_near_miss_outside_exclusion_arrange_zero_matches_native() {
    verify_sliced(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (19, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::Stock,
    );
}

#[test]
fn plain_near_miss_outside_collision_volume_matches_native() {
    verify_sliced(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (19, 0, 0))], &[(1, None)]),
        "plain.3mf",
        Preset::CollisionVolumesAuto,
    );
}

#[derive(Clone, Copy, PartialEq)]
enum Preset {
    Stock,
    CollisionVolumesAuto,
    CollisionVolumesNonBbl,
}

fn prepare(
    root: &Path,
    preset: Preset,
    input: &[u8],
    name: &str,
) -> Option<(OrcaRunner, Vec<OsString>)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let presets = preset_files(root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    if preset != Preset::Stock {
        let machine_path = Path::new(&presets[0]);
        let mut value: Value = serde_json::from_slice(&fs::read(machine_path).unwrap()).unwrap();
        value["bed_exclude_area"] = Value::Array(Vec::new());
        value["bed_exclude_volumes"] = "0x0,18x0,18x28,0x28".into();
        if preset == Preset::CollisionVolumesNonBbl {
            value["printer_model"] = "Prusa Research MK4".into();
        }
        fs::write(machine_path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    }
    let input_path = root.join(name);
    fs::write(&input_path, input).unwrap();
    let settings = format!("{};{}", presets[0], presets[1]);
    let argv = vec![
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--arrange"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(&presets[2]),
        input_path.into_os_string(),
    ];
    Some((runner, argv))
}

fn inventory(directory: &Path) -> Vec<String> {
    let mut names = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}

fn verify_refused(input: &[u8], name: &str, preset: Preset) {
    let root = tempfile::Builder::new()
        .prefix("exclusion-collision-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let Some((runner, argv)) = prepare(&root, preset, input, name) else {
        return;
    };
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(192),
        "Native: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_out = root.join("native/cwd/out");
    assert_eq!(inventory(&native_out), ["result.json"], "Native: {root:?}");
    let native_report = fs::read(native_out.join("result.json")).unwrap();

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(192),
        "Ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(inventory(&ares_out), ["result.json"], "Ares: {root:?}");
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&native_report),
        result_comparison_bytes(&ares_report),
        "result.json: {root:?}"
    );
}

fn verify_sliced(input: &[u8], name: &str, preset: Preset) {
    let root = tempfile::Builder::new()
        .prefix("exclusion-collision-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let Some((runner, argv)) = prepare(&root, preset, input, name) else {
        return;
    };
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_out = root.join("native/cwd/out");
    assert_eq!(
        inventory(&native_out),
        ["plate_1.gcode", "result.json"],
        "Native: {root:?}"
    );

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        ["plate_1.gcode", "result.json"],
        "Ares: {root:?}"
    );
    assert_eq!(
        banner_normalized(&fs::read(native_out.join("plate_1.gcode")).unwrap()),
        banner_normalized(&fs::read(ares_out.join("plate_1.gcode")).unwrap()),
        "gcode: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "result.json: {root:?}"
    );
}
