//! Zero first-layer placeholder bounds for empty hulls (`GCode.cpp:3890-3933`,
//! `3970-4000`).

use serde_json::json;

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
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(work.join("input.3mf"), MK4_STOCK).unwrap();
    stages::run(
        runner.bin(),
        MK4_BELT_ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    std::fs::rename(&out, work.join("native")).unwrap();
    let native = std::fs::read(work.join("native/plate_1.gcode")).unwrap();
    std::fs::create_dir(&out).unwrap();
    let result = super::run_ares_with_args(&work, &MK4_BELT_ARGS);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = std::fs::read(out.join("plate_1.gcode")).unwrap();
    let native = std::str::from_utf8(&native).unwrap();
    let actual = std::str::from_utf8(&actual).unwrap();
    let expected = start_region(native);
    let actual = start_region(actual);
    assert!(
        expected.iter().any(|line| line.starts_with("M555 ")),
        "Native start region did not render the M555 bounds line in {work:?}"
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
