//! `in_head_wrap_detect_zone` includes instance bounding boxes
//! (`GCode.cpp:3936-3959`; `Print.cpp:7124-7126`; `Model.cpp:1782-1793`).

use std::fs;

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
const MK4_FLAT_ARGS: [&str; 6] = [
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--belt-printer=0",
    "input.3mf",
];
const HEAD_WRAP_START: &str = "\
; HEADWRAP {in_head_wrap_detect_zone}
G90
";

#[test]
fn mk4_belt_head_wrap_detect_zone_start_region_matches_native() {
    compare_mk4_head_wrap("head-wrap-belt", &MK4_BELT_ARGS);
    compare_mk4_head_wrap("head-wrap-flat", &MK4_FLAT_ARGS);
}

fn mk4_head_wrap_project() -> Vec<u8> {
    super::rewrite_project(MK4_STOCK, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.insert(
            "head_wrap_detect_zone".to_owned(),
            json!(["0x0", "250x0", "250x210", "0x210"]),
        );
        config.insert("machine_start_gcode".to_owned(), json!(HEAD_WRAP_START));
        serde_json::to_vec(&config).unwrap()
    })
}

fn compare_mk4_head_wrap(name: &str, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("head-wrap detect zone requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), mk4_head_wrap_project()).unwrap();
    stages::run(
        runner.bin(),
        args.iter().map(|arg| (*arg).to_owned()),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    let native = std::str::from_utf8(&native).unwrap();
    let expected = start_region(native);
    assert!(
        expected.contains(&"; HEADWRAP true"),
        "Native start region did not render the head-wrap zone hit in {work:?}"
    );
    fs::create_dir(&out).unwrap();
    let result = super::run_ares_with_args(&work, args);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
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
        if line == ";LAYER_CHANGE" {
            return region;
        }
    }
    panic!("missing first ;LAYER_CHANGE");
}
