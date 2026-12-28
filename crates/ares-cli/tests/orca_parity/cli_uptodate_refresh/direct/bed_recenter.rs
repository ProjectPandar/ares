use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::super::gcodes_support::repack_file;

const DIAGNOSTIC: &str =
    "Prime tower is partially outside the printable area, and it cannot be printed.";

#[derive(Clone, Copy)]
enum Route {
    Refreshed,
    Saved,
    OffBed,
}

#[test]
fn refreshed_placement() {
    compare("refreshed_placement", Route::Refreshed);
}

#[test]
fn saved_placement() {
    compare("saved_placement", Route::Saved);
}

#[test]
fn off_bed_tower() {
    compare("off_bed_tower", Route::OffBed);
}

fn compare(case: &str, route: Route) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input =
        fs::read(repo_root().join("tests/parity/acceleration-jerk-variants/endpoint-contact.3mf"))
            .unwrap();
    fs::write(root.join("case.txt"), case).unwrap();
    let native = root.join("native");
    let ares = root.join("ares");
    let native_output = run(runner.bin(), &native, &input, route);
    let run_ares = || run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &input, route);
    if matches!(route, Route::OffBed) {
        let expected = check_rejection(&native, &native_output);
        let actual = check_rejection(&ares, &run_ares());
        assert_eq!(actual["error_string"], expected["error_string"], "{root:?}");
    } else {
        let expected = check_slice(&native, &native_output, route);
        let actual = check_slice(&ares, &run_ares(), route);
        assert_xy(actual.0, expected.0, "tower anchor", &ares);
        assert_xy(actual.1, expected.1, "inner wall center", &ares);
    }
}

fn run(bin: &Path, directory: &Path, input: &[u8], route: Route) -> Output {
    fs::create_dir_all(directory.join("out")).unwrap();
    let tmp = directory.join("tmp");
    fs::create_dir(&tmp).unwrap();
    let model = directory.join("model.3mf");
    if matches!(route, Route::OffBed) {
        repack_file(input, &model, |settings| {
            settings.insert(
                "bed_exclude_area".into(),
                json!(["312x0", "324x0", "324x200", "312x200"]),
            );
        });
    } else {
        fs::write(&model, input).unwrap();
    }
    let refresh = (!matches!(route, Route::Saved)).then_some("--uptodate");
    let argv: Vec<_> = refresh
        .into_iter()
        .chain(["--slice", "1", "--outputdir", "out", "model.3mf"])
        .collect();
    fs::write(directory.join("argv.txt"), argv.join("\n")).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .args(argv)
            .current_dir(directory)
            .env("TMPDIR", tmp),
    );
    fs::write(
        directory.join("exit"),
        format!("{}\n", result.status.code().unwrap()),
    )
    .unwrap();
    fs::write(directory.join("stdout.log"), &result.stdout).unwrap();
    fs::write(directory.join("stderr.log"), &result.stderr).unwrap();
    result
}

fn check_status(directory: &Path, output: &Output, code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(code.rem_euclid(256)),
        "{directory:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report_path = directory.join("out/result.json");
    let report: Value = serde_json::from_slice(&fs::read(report_path).unwrap()).unwrap();
    assert_eq!(report["return_code"], code, "{directory:?}");
    report
}

fn check_rejection(directory: &Path, output: &Output) -> Value {
    let report = check_status(directory, output, -64);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.lines().any(|line| line == DIAGNOSTIC),
        "{directory:?}: {stderr}"
    );
    for path in [directory.to_path_buf(), directory.join("out")] {
        assert!(
            fs::read_dir(path).unwrap().all(|entry| {
                entry
                    .unwrap()
                    .path()
                    .extension()
                    .is_none_or(|ext| ext != "gcode")
            }),
            "unexpected G-code: {directory:?}"
        );
    }
    report
}

fn check_slice(directory: &Path, output: &Output, route: Route) -> ([f64; 2], [f64; 2]) {
    check_status(directory, output, 0);
    let gcode = fs::read_to_string(directory.join("out/plate_1.gcode")).unwrap();
    let anchor = ["wipe_tower_x", "wipe_tower_y"].map(|key| setting(&gcode, key).parse().unwrap());
    let center = first_inner_wall_center(&gcode);
    let (tower, expected_anchor, expected_center) = match route {
        Route::Refreshed => ("1", [109.514, 136.946], [204.514, 26.947]),
        Route::Saved => ("0", [15.0, 220.0], [110.0, 110.0]),
        Route::OffBed => unreachable!(),
    };
    assert_eq!(
        setting(&gcode, "enable_prime_tower"),
        tower,
        "{directory:?}"
    );
    assert_xy(anchor, expected_anchor, "tower anchor", directory);
    assert_xy(center, expected_center, "inner wall center", directory);
    (anchor, center)
}

fn setting<'a>(gcode: &'a str, key: &str) -> &'a str {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap()
}

fn first_inner_wall_center(gcode: &str) -> [f64; 2] {
    let (_, object) = gcode.split_once("; printing object overhang.stl ").unwrap();
    let (_, wall) = object.split_once(";TYPE:Inner wall").unwrap();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    // Take the first loop's extruded XY moves, stopping at the next travel.
    for motion in wall.lines().filter_map(|line| line.strip_prefix("G1 X")) {
        let mut axes = motion.split_whitespace();
        let x = axes.next().unwrap();
        let y = axes.next().unwrap().strip_prefix('Y').unwrap();
        if !axes.any(|word| word.starts_with('E')) {
            break;
        }
        for (axis, coordinate) in [x, y]
            .map(|v| v.parse::<f64>().unwrap())
            .into_iter()
            .enumerate()
        {
            min[axis] = min[axis].min(coordinate);
            max[axis] = max[axis].max(coordinate);
        }
    }
    assert!(
        (0..2).all(|axis| min[axis] < max[axis]),
        "missing first inner wall loop"
    );
    std::array::from_fn(|axis| min[axis].midpoint(max[axis]))
}

fn assert_xy(actual: [f64; 2], expected: [f64; 2], label: &str, directory: &Path) {
    assert!(
        actual
            .into_iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() <= 0.001),
        "{directory:?}: {label}: {actual:?} vs {expected:?}"
    );
}
