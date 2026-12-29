//! Belt-printer post-export printable-area check parity
//! (`GCodeProcessor.cpp:2930-3112`).

#[path = "belt_printable_area/fixture.rs"]
mod fixture;
#[path = "belt_printable_area/infinite_y.rs"]
mod infinite_y;

use crate::{OrcaRunner, golden, runner::stages};
use fixture::{ALONG_REVERSE, PlateSpec, TWO_PART_RENAMED};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const ERROR: &str = "Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer.";

fn normalized(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !key.contains("_time") && key.as_str() != "version")
                .map(|(key, value)| (key.clone(), normalized(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(normalized).collect()),
        other => other.clone(),
    }
}

struct Case<'a> {
    name: &'a str,
    project: &'a [u8],
    plate: u32,
    expect_failure: bool,
    compare_gcode: bool,
}

fn run_case(runner: &OrcaRunner, root: &Path, spec: &Case<'_>) {
    let Case {
        name,
        project,
        plate,
        expect_failure,
        compare_gcode,
    } = *spec;
    let case = root.join(name);
    fs::create_dir_all(case.join("native")).unwrap();
    fs::create_dir_all(case.join("ares")).unwrap();
    let input = case.join("input.3mf");
    fs::write(&input, project).unwrap();
    let args = [
        "--slice".to_owned(),
        plate.to_string(),
        "--outputdir".to_owned(),
        case.join("native").to_str().unwrap().to_owned(),
        input.to_str().unwrap().to_owned(),
    ];
    let native = stages::run(runner.bin(), args, stages::Stage::Slice, &case);
    let native_code = match native {
        Ok(()) => 0,
        Err(error) => {
            assert_eq!(
                error.kind,
                stages::FailureKind::Process,
                "{name}: native failed before slicing: {error:?}"
            );
            error
                .captured
                .as_ref()
                .and_then(|captured| captured.code)
                .unwrap()
        }
    };
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&case)
        .args([
            "--slice",
            &plate.to_string(),
            "--outputdir",
            "ares",
            "input.3mf",
        ])
        .output()
        .unwrap();
    let ares_code = output.status.code().unwrap();
    if cfg!(unix) {
        assert_eq!(native_code, ares_code, "{name}: exit code");
    }
    let native_result: Value =
        serde_json::from_slice(&fs::read(case.join("native/result.json")).unwrap()).unwrap();
    let ares_result: Value =
        serde_json::from_slice(&fs::read(case.join("ares/result.json")).unwrap()).unwrap();
    let expected = if expect_failure { -102 } else { 0 };
    assert_eq!(
        native_result["return_code"], expected,
        "{name}: native return"
    );
    assert_eq!(
        normalized(&native_result),
        normalized(&ares_result),
        "{name}: result.json"
    );
    let expected_error = if expect_failure { ERROR } else { "Success." };
    assert_eq!(ares_result["error_string"], expected_error, "{name}");
    if compare_gcode {
        let gcode = format!("plate_{plate}.gcode");
        let native_gcode = fs::read(case.join("native").join(&gcode)).ok();
        let ares_gcode = fs::read(case.join("ares").join(&gcode)).ok();
        match (native_gcode, ares_gcode) {
            (Some(native), Some(ares)) => {
                golden::compare_ordered_bytes_generator_only(&native, &ares)
                    .unwrap_or_else(|error| panic!("{name}: G-code differs: {error}"))
            }
            (None, None) => {}
            (native, ares) => panic!(
                "{name}: gcode presence differs: native={} ares={}",
                native.is_some(),
                ares.is_some()
            ),
        }
    }
}

#[test]
fn tall_multi_plate_belt_plate_three_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let project = fixture::build(
        TWO_PART_RENAMED,
        PlateSpec {
            plates: 3,
            local: (155.0, 100.0),
            edits: Vec::new(),
        },
    );
    run_case(
        &runner,
        root.path(),
        &Case {
            name: "tall-multi-plate3",
            project: &project,
            plate: 3,
            expect_failure: false,
            compare_gcode: true,
        },
    );
}

#[test]
fn spiral_by_object_actual_speed_split_rejects_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let project = fixture::edit_settings(
        ALONG_REVERSE,
        &[
            ("spiral_mode", json!("1")),
            ("print_sequence", json!("by object")),
        ],
    );
    run_case(
        &runner,
        root.path(),
        &Case {
            name: "spiral-by-object",
            project: &project,
            plate: 1,
            expect_failure: true,
            compare_gcode: true,
        },
    );
}

fn remap(axis: &str) -> [&'static str; 3] {
    if axis == "x" {
        ["rev_x", "pos_z", "pos_y"]
    } else {
        ["pos_z", "pos_y", "pos_x"]
    }
}

fn edge_local(edge: &str) -> (f64, f64) {
    match edge {
        "left" => (2.0, 100.0),
        "right" => (208.0, 100.0),
        "bottom" => (100.0, 2.0),
        _ => (100.0, 208.0),
    }
}

fn grid_plate(axis: &str, plates: usize) -> u32 {
    match (axis, plates) {
        ("x", 1) | ("y", 1) => 1,
        ("x", 3) => 2,
        ("y", 3) => 3,
        ("x", 5) => 3,
        ("y", 5) => 4,
        _ => unreachable!(),
    }
}

fn grid_edits(
    axis: &str,
    angle: i32,
    sequence: &str,
    tower: bool,
    failure: bool,
) -> Vec<(String, Value)> {
    let [remap_x, remap_y, remap_z] = remap(axis);
    let brim = if failure { "5" } else { "0" };
    vec![
        ("belt_slice_rotation".to_owned(), json!(axis)),
        (
            "belt_slice_rotation_angle".to_owned(),
            json!(angle.to_string()),
        ),
        ("gcode_remap_x".to_owned(), json!(remap_x)),
        ("gcode_remap_y".to_owned(), json!(remap_y)),
        ("gcode_remap_z".to_owned(), json!(remap_z)),
        ("print_sequence".to_owned(), json!(sequence)),
        ("enable_prime_tower".to_owned(), json!(u8::from(tower))),
        ("brim_type".to_owned(), json!("outer_only")),
        ("brim_width".to_owned(), json!(brim)),
    ]
}

struct GridCase<'a> {
    plates: usize,
    axis: &'a str,
    angle: i32,
    sequence: &'a str,
    tower: bool,
    edge: &'a str,
    failure: bool,
}

impl GridCase<'_> {
    fn name(&self) -> String {
        let tower = if self.tower { "tower" } else { "no-tower" };
        let boundary = if self.failure { "fail" } else { "pass" };
        format!(
            "grid-{}-{}{}-{}-{tower}-{}-{boundary}",
            self.plates, self.axis, self.angle, self.sequence, self.edge
        )
    }
}

const GRID_CASES: [GridCase<'static>; 8] = [
    GridCase {
        plates: 1,
        axis: "x",
        angle: 45,
        sequence: "by-layer",
        tower: false,
        edge: "left",
        failure: false,
    },
    GridCase {
        plates: 1,
        axis: "x",
        angle: 45,
        sequence: "by-object",
        tower: true,
        edge: "right",
        failure: true,
    },
    GridCase {
        plates: 3,
        axis: "x",
        angle: 30,
        sequence: "by-object",
        tower: false,
        edge: "left",
        failure: true,
    },
    GridCase {
        plates: 5,
        axis: "x",
        angle: 30,
        sequence: "by-layer",
        tower: true,
        edge: "right",
        failure: false,
    },
    GridCase {
        plates: 1,
        axis: "y",
        angle: 45,
        sequence: "by-object",
        tower: true,
        edge: "bottom",
        failure: false,
    },
    GridCase {
        plates: 3,
        axis: "y",
        angle: 45,
        sequence: "by-layer",
        tower: false,
        edge: "top",
        failure: true,
    },
    GridCase {
        plates: 5,
        axis: "y",
        angle: 30,
        sequence: "by-layer",
        tower: true,
        edge: "bottom",
        failure: true,
    },
    GridCase {
        plates: 3,
        axis: "y",
        angle: 30,
        sequence: "by-object",
        tower: false,
        edge: "top",
        failure: false,
    },
];

#[test]
fn multi_plate_belt_edge_grid_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    for spec in GRID_CASES {
        let (x, y) = edge_local(spec.edge);
        let plate = grid_plate(spec.axis, spec.plates);
        let project = fixture::build(
            ALONG_REVERSE,
            PlateSpec {
                plates: spec.plates,
                local: (x, y),
                edits: grid_edits(
                    spec.axis,
                    spec.angle,
                    spec.sequence,
                    spec.tower,
                    spec.failure,
                ),
            },
        );
        let name = spec.name();
        run_case(
            &runner,
            root.path(),
            &Case {
                name: &name,
                project: &project,
                plate,
                expect_failure: spec.failure,
                compare_gcode: true,
            },
        );
    }
}
