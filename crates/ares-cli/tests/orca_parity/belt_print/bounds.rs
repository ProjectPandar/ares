//! First-layer placeholder bounds and center for tilted-belt projects
//! (`GCode.cpp:3890-3933,3970-4000`; `Print.cpp:3197-3238`).

use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{OrcaRunner, golden, runner::stages};

const MK4_STOCK: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const MK4_BELT_ARGS: [&str; 6] = [
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--belt-printer=1",
    "input.3mf",
];
const ZERO_BOUNDS_START: &str = "\
; MIN {first_layer_print_min[0]} {first_layer_print_min[1]} MAX {first_layer_print_max[0]} {first_layer_print_max[1]} SIZE {first_layer_print_size[0]} {first_layer_print_size[1]} CENTER {first_layer_center_no_wipe_tower[0]} {first_layer_center_no_wipe_tower[1]}
; HULL {size(first_layer_print_convex_hull)}
; MESH {adaptive_bed_mesh_min[0]} {adaptive_bed_mesh_min[1]} {adaptive_bed_mesh_max[0]} {adaptive_bed_mesh_max[1]} {bed_mesh_probe_count[0]} {bed_mesh_probe_count[1]} {bed_mesh_algo}
G90
";
const CENTER_START: &str = "\
; CENTER {first_layer_center_no_wipe_tower[0]} {first_layer_center_no_wipe_tower[1]}
G90
";

#[test]
fn tilted_belt_zero_first_layer_bounds_match_native() {
    super::compare(
        "bounds-zero-tilted",
        true,
        false,
        &[
            ("belt_slice_rotation_angle", json!("45")),
            ("machine_start_gcode", json!(ZERO_BOUNDS_START)),
        ],
    );
}

#[test]
fn mk4_belt_zero_first_layer_start_region_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("zero first-layer bounds require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join("bounds-zero-mk4");
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), MK4_STOCK).unwrap();
    stages::run(
        runner.bin(),
        MK4_BELT_ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = super::run_ares_with_args(&work, &MK4_BELT_ARGS);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &actual)
        .unwrap_or_else(|error| panic!("complete output: {error}; {work:?}"));
    let native = std::str::from_utf8(&native).unwrap();
    let actual = std::str::from_utf8(&actual).unwrap();
    assert_start_region_matches(&work, native, actual, "M555 ");
}

#[test]
fn mk4_belt_center_start_region_matches_native() {
    compare_mk4_center("bounds-center-belt-brim", None, true);
    compare_mk4_center("bounds-center-no-brim", Some("no_brim"), false);
}

fn mk4_center_project(brim_type: Option<&str>) -> Vec<u8> {
    super::rewrite_project(MK4_STOCK, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.insert("machine_start_gcode".to_owned(), json!(CENTER_START));
        if let Some(brim_type) = brim_type {
            config.insert("brim_type".to_owned(), json!(brim_type));
        }
        serde_json::to_vec(&config).unwrap()
    })
}

fn compare_mk4_center(name: &str, brim_type: Option<&str>, has_belt_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("first-layer center requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), mk4_center_project(brim_type)).unwrap();
    stages::run(
        runner.bin(),
        MK4_BELT_ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native_bytes = fs::read(work.join("native/plate_1.gcode")).unwrap();
    let native = std::str::from_utf8(&native_bytes).unwrap();
    assert_eq!(
        native.lines().any(|line| line == ";TYPE:Brim"),
        has_belt_brim,
        "unexpected Native brim presence in {work:?}"
    );
    fs::create_dir(&out).unwrap();
    let result = super::run_ares_with_args(&work, &MK4_BELT_ARGS);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native_bytes, &actual)
        .unwrap_or_else(|error| panic!("complete output: {error}; {work:?}"));
    let actual = std::str::from_utf8(&actual).unwrap();
    assert_start_region_matches(&work, native, actual, "; CENTER ");
}

fn assert_start_region_matches(work: &Path, native: &str, actual: &str, marker: &str) {
    let expected = start_region(native);
    let actual = start_region(actual);
    assert!(
        expected.iter().any(|line| line.starts_with(marker)),
        "Native start region did not render {marker:?} in {work:?}"
    );
    if let Some(difference) =
        golden::first_difference(expected.join("\n").as_bytes(), actual.join("\n").as_bytes())
    {
        panic!("start region differs: {difference}; {work:?}");
    }
}

fn start_region(gcode: &str) -> Vec<&str> {
    let mut region = Vec::new();
    for line in gcode
        .lines()
        .skip_while(|line| *line != "; EXECUTABLE_BLOCK_START")
    {
        region.push(line);
        if line == ";LAYER_CHANGE" {
            return region;
        }
    }
    panic!("missing first ;LAYER_CHANGE");
}
