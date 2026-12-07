use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

use super::{REFRESH_ARGS, assert_pair_succeeded, fixture, run_pair};

const SAVED_AREA: [&str; 4] = ["0x0", "250x0", "250x210", "0x210"];
const LARGER_AREA: [&str; 4] = ["0x0", "280x0", "280x230", "0x230"];

enum Route {
    Larger,
    Saved,
    Equal,
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    inner_wall_center: [f64; 2],
    tower_anchor: [f64; 2],
}

#[test]
fn larger_bed_recentered() {
    compare("larger_bed_recentered", Route::Larger);
}

#[test]
fn saved_pose_preserved() {
    compare("saved_pose_preserved", Route::Saved);
}

#[test]
fn equal_bed_pose_preserved() {
    compare("equal_bed_pose_preserved", Route::Equal);
}

fn compare(case: &str, route: Route) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let (native, ares) = fixture(root);
    let (area, expected) = if matches!(route, Route::Larger) {
        for directory in [&native, &ares] {
            let machine_path = directory.join("machine.json");
            let mut machine: Value =
                serde_json::from_slice(&fs::read(&machine_path).unwrap()).unwrap();
            machine["printable_area"] = json!(LARGER_AREA);
            fs::write(machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
        }
        (
            LARGER_AREA,
            Pose {
                inner_wall_center: [140.0, 115.0],
                tower_anchor: [30.0, 230.0],
            },
        )
    } else {
        (
            SAVED_AREA,
            Pose {
                inner_wall_center: [125.0, 105.0],
                tower_anchor: [15.0, 220.0],
            },
        )
    };
    let refresh_args = match route {
        Route::Saved => &[],
        Route::Larger | Route::Equal => REFRESH_ARGS,
    };
    let argv = [
        refresh_args,
        &["--slice", "1", "--outputdir", "out", "retained.3mf"],
    ]
    .concat();
    fs::write(root.join("argv.txt"), argv.join("\n")).unwrap();
    let (native_output, ares_output) = run_pair(&runner, &native, &ares, &argv);
    for (directory, output) in [(&native, &native_output), (&ares, &ares_output)] {
        fs::write(
            directory.join("exit"),
            format!("{}\n", output.status.code().unwrap()),
        )
        .unwrap();
        fs::write(directory.join("stdout.log"), &output.stdout).unwrap();
        fs::write(directory.join("stderr.log"), &output.stderr).unwrap();
    }
    assert_pair_succeeded(&native_output, &ares_output, root);
    let area = area.join(",");
    let native_pose = read_pose(&native, &area);
    let ares_pose = read_pose(&ares, &area);
    assert_pose(native_pose, expected, &native);
    assert_pose(ares_pose, native_pose, &ares);
}

fn read_pose(directory: &Path, area: &str) -> Pose {
    let report: Value =
        serde_json::from_slice(&fs::read(directory.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{directory:?}");
    let gcode = fs::read_to_string(directory.join("out/plate_1.gcode")).unwrap();
    for (key, expected) in [
        ("printable_area", area),
        ("bed_shape", area),
        ("printable_height", "210"),
        ("enable_prime_tower", "0"),
    ] {
        assert_eq!(setting(&gcode, key), expected, "{directory:?}: {key}");
    }
    Pose {
        inner_wall_center: first_inner_wall_center(&gcode),
        tower_anchor: ["wipe_tower_x", "wipe_tower_y"]
            .map(|key| setting(&gcode, key).parse().unwrap()),
    }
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
    let (_, object) = gcode.split_once("; printing object cube10.stl ").unwrap();
    let (_, wall) = object.split_once(";TYPE:Inner wall").unwrap();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for motion in wall
        .lines()
        .take_while(|line| !line.starts_with(';'))
        .filter_map(|line| line.strip_prefix("G1 X"))
    {
        let mut axes = motion.split_whitespace();
        let x = axes.next().unwrap();
        let y = axes.next().unwrap().strip_prefix('Y').unwrap();
        if !axes.any(|axis| axis.starts_with('E')) {
            break;
        }
        for (axis, value) in [x, y]
            .map(|axis| axis.parse::<f64>().unwrap())
            .into_iter()
            .enumerate()
        {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    assert!(
        (0..2).all(|axis| min[axis] < max[axis]),
        "missing first inner wall loop"
    );
    std::array::from_fn(|axis| min[axis].midpoint(max[axis]))
}

fn assert_pose(actual: Pose, expected: Pose, directory: &Path) {
    assert!(
        [actual.inner_wall_center, actual.tower_anchor]
            .into_iter()
            .flatten()
            .zip(
                [expected.inner_wall_center, expected.tower_anchor]
                    .into_iter()
                    .flatten()
            )
            .all(|(actual, expected)| (actual - expected).abs() <= 0.001),
        "{directory:?}: placement {actual:?}, expected {expected:?}"
    );
}
