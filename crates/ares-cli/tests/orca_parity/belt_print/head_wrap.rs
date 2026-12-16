//! `in_head_wrap_detect_zone` includes instance bounding boxes
//! (`GCode.cpp:3936-3959`; `Print.cpp:7124-7126`; `Model.cpp:1782-1793`).

use std::fs;

use serde_json::{Value, json};

use crate::{OrcaRunner, golden, runner::stages};

const MK4_STOCK: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const MK4_BELT_ARGS: [&str; 6] = [
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--belt-printer=1",
    "input.3mf",
];
const MK4_FLAT_ARGS: [&str; 6] = [
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--belt-printer=0",
    "input.3mf",
];
const PLATE_TWO_ARGS: [&str; 5] = ["--slice", "2", "--outputdir", "out", "input.3mf"];
const BED_ZONE: [&str; 4] = ["0x0", "250x0", "250x210", "0x210"];
const INSIDE_FOOTPRINT_ZONE: [&str; 4] = ["120x100", "130x100", "130x110", "120x110"];
const CONTAINED_HULL_ZONE: [&str; 4] = ["156.2x74.8", "157.2x74.8", "157.2x76.5", "156.2x76.5"];
const PLATE_LOCAL_ZONE: [&str; 4] = ["90x100", "100x100", "100x120", "90x120"];
const HEAD_WRAP_START: &str = "\
; HEADWRAP {in_head_wrap_detect_zone}
G90
";

#[test]
fn mk4_belt_head_wrap_detect_zone_start_region_matches_native() {
    compare_mk4_head_wrap("head-wrap-belt", &MK4_BELT_ARGS);
    compare_mk4_head_wrap("head-wrap-flat", &MK4_FLAT_ARGS);
}

#[test]
fn mk4_head_wrap_detect_zone_inside_footprint_matches_native() {
    compare_head_wrap(
        "head-wrap-inside-footprint",
        mk4_head_wrap_project(&INSIDE_FOOTPRINT_ZONE, true),
        &MK4_FLAT_ARGS,
        "plate_1.gcode",
        "; HEADWRAP false",
    );
}

#[test]
fn mk4_head_wrap_detect_zone_contained_hull_crossing_matches_native() {
    compare_head_wrap(
        "head-wrap-contained-hull",
        mk4_head_wrap_project(&CONTAINED_HULL_ZONE, true),
        &MK4_FLAT_ARGS,
        "plate_1.gcode",
        "; HEADWRAP false",
    );
}

#[test]
fn plate_two_head_wrap_detect_zone_uses_plate_offset_matches_native() {
    compare_head_wrap(
        "head-wrap-plate-two",
        rewrite_settings(TWO_PLATES, |config| {
            config.insert("head_wrap_detect_zone".to_owned(), json!(PLATE_LOCAL_ZONE));
            config.insert("machine_start_gcode".to_owned(), json!(HEAD_WRAP_START));
        }),
        &PLATE_TWO_ARGS,
        "plate_2.gcode",
        "; HEADWRAP true",
    );
}

fn mk4_head_wrap_project(zone: &[&str], clean: bool) -> Vec<u8> {
    rewrite_settings(MK4_STOCK, |config| {
        config.insert("head_wrap_detect_zone".to_owned(), json!(zone));
        config.insert("machine_start_gcode".to_owned(), json!(HEAD_WRAP_START));
        if clean {
            config.insert("brim_type".to_owned(), json!("no_brim"));
            config.insert("skirt_height".to_owned(), json!("0"));
        }
    })
}

fn rewrite_settings(source: &[u8], edit: impl Fn(&mut serde_json::Map<String, Value>)) -> Vec<u8> {
    super::rewrite_project(source, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        edit(&mut config);
        serde_json::to_vec(&config).unwrap()
    })
}

fn compare_mk4_head_wrap(name: &str, args: &[&str]) {
    compare_head_wrap(
        name,
        mk4_head_wrap_project(&BED_ZONE, false),
        args,
        "plate_1.gcode",
        "; HEADWRAP true",
    );
}

fn compare_head_wrap(
    name: &str,
    project: Vec<u8>,
    args: &[&str],
    gcode_name: &str,
    expected_line: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("head-wrap detect zone requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), project).unwrap();
    stages::run(
        runner.bin(),
        args.iter().map(|arg| (*arg).to_owned()),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native").join(gcode_name)).unwrap();
    let native = std::str::from_utf8(&native).unwrap();
    let expected = start_region(native);
    assert!(
        expected.contains(&expected_line),
        "Native start region did not render {expected_line:?} in {work:?}"
    );
    fs::create_dir(&out).unwrap();
    let result = super::run_ares_with_args(&work, args);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = fs::read(out.join(gcode_name)).unwrap();
    let actual = std::str::from_utf8(&actual).unwrap();
    let actual = start_region(actual);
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
        if line == ";LAYER_CHANGE" || line == "; CHANGE_LAYER" {
            return region;
        }
    }
    panic!("missing first layer-change marker");
}
