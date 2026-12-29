use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts, case_support::cli_run as run, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const ABSENT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/object-layer-profiles/selected-plate-absent.3mf"
);
const RANGES: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/layer-ranges.3mf");
const PROFILE: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/selected-plate.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/modifier.3mf");
const SEAM: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/seam-painted.3mf");
const TRANSFORM_GROUP_RANGES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/object-layer-profiles/transform-group-ranges.3mf"
);

#[test]
fn plain_slice_shared_object_reuses_representative_layer_ranges() {
    let Some(gcode) = compare_plain_slice("ranges", RANGES) else {
        return;
    };
    // v2.5.5 PrintObjectSlice.cpp:194-222 emits the top Z 0.7 as well.
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.4,0.5,0.6,0.7");
}

#[test]
fn plain_slice_absent_pair_control() {
    let Some(gcode) = compare_plain_slice("absent", ABSENT) else {
        return;
    };
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.5,0.7");
}

#[test]
fn plain_slice_layer_profile_pair_control() {
    let Some(gcode) = compare_plain_slice("profile", PROFILE) else {
        return;
    };
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.45,0.486667,0.6,0.611111");
}

#[test]
fn plain_slice_modifier_pair_control() {
    let Some(gcode) = compare_plain_slice("modifier", MODIFIER) else {
        return;
    };
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.5,0.7");
}

#[test]
fn plain_slice_seam_painted_pair_control() {
    let Some(gcode) = compare_plain_slice("seam", SEAM) else {
        return;
    };
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.5,0.7");
}

#[test]
fn plain_slice_shared_object_per_group_representative_layer_ranges() {
    let Some(gcode) = compare_plain_slice("transform-groups", TRANSFORM_GROUP_RANGES) else {
        return;
    };
    assert_eq!(layer_zs(&gcode).join(","), "0.3,0.4,0.45,0.5,0.6,0.7");
}

fn compare_plain_slice(label: &str, fixture: &[u8]) -> Option<Vec<u8>> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(&format!("shared-object-layers-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture_path = root.join("fixture.3mf");
    fs::write(&fixture_path, fixture).unwrap();
    let resave_argv = vec![
        OsString::from("--export-3mf"),
        OsString::from("saved.3mf"),
        fixture_path.into_os_string(),
    ];
    let resave = run(runner.bin(), &root, "resave", &resave_argv);
    assert_eq!(
        resave.status.code(),
        Some(0),
        "Native resave failed: {root:?}\n{}",
        String::from_utf8_lossy(&resave.stderr)
    );
    let argv = vec![
        OsString::from("--debug"),
        OsString::from("0"),
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        root.join("resave/cwd/saved.3mf").into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native slice failed: {root:?}\n{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_gcode = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    let native_report = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares slice failed: {root:?}\n{}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let ares_gcode = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    let ares_report = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&native_report),
        result_comparison_bytes(&ares_report),
        "result.json: {root:?}"
    );
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("{label}: {error}; {root:?}"));
    Some(native_gcode)
}

fn layer_zs(gcode: &[u8]) -> Vec<&str> {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix(";Z:"))
        .collect()
}
