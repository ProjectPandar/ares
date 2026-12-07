use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{
    super::gcodes_support::repack_file_with_entry, REFRESH_ARGS, assert_pair_succeeded, run_pair,
};
use crate::runner::OrcaRunner;

#[path = "larger_bed_multiplate/exclusion.rs"]
mod exclusion;
#[path = "larger_bed_multiplate/forced_arrange.rs"]
mod forced_arrange;
#[path = "larger_bed_multiplate/global_arrange.rs"]
mod global_arrange;
#[path = "larger_bed_multiplate/replacement_arrange.rs"]
mod replacement_arrange;

const SOURCE: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const PLATES: [&str; 2] = ["plate_1.gcode", "plate_2.gcode"];
const SAVED_AREA: [&str; 4] = ["0x0", "220x0", "220x220", "0x220"];
const LARGER_AREA: [&str; 4] = ["0x0", "250x0", "250x240", "0x240"];

enum Route {
    Larger,
    Saved,
    Equal,
    EqualExclusion { changed: bool },
    Replacement,
}

type Pose = [[f64; 4]; 2];

#[test]
fn larger_bed_moves_both_saved_plates() {
    compare("larger_bed_moves_both_saved_plates", Route::Larger);
}

#[test]
fn saved_two_plate_pose_preserved() {
    compare("saved_two_plate_pose_preserved", Route::Saved);
}

#[test]
fn equal_bed_two_plate_pose_preserved() {
    compare("equal_bed_two_plate_pose_preserved", Route::Equal);
}

#[test]
fn larger_bed_moves_selected_saved_plate() {
    compare_selected("larger_bed_moves_selected_saved_plate", Route::Larger);
}

#[test]
fn selected_saved_pose_preserved() {
    compare_selected("selected_saved_pose_preserved", Route::Saved);
}

#[test]
fn selected_equal_bed_pose_preserved() {
    compare_selected("selected_equal_bed_pose_preserved", Route::Equal);
}

fn compare(case: &str, route: Route) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let (area, expected) = expected_layout(&route);
    let (native, ares) = slice_fixture(&runner, root, route, area, (&["0"], None));
    let area = area.join(",");
    let native_pose = read_pose(&native, &area);
    let ares_pose = read_pose(&ares, &area);
    assert_pose(native_pose, expected, &native);
    assert_pose(ares_pose, native_pose, &ares);
}

fn compare_selected(case: &str, route: Route) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("case.txt"), case).unwrap();
    let (area, expected) = expected_layout(&route);
    let (native, ares) = slice_fixture(&runner, root, route, area, (&["2"], None));
    assert_selected_pose(&native, &ares, &area.join(","), expected);
}

fn assert_selected_pose(native: &Path, ares: &Path, area: &str, expected: Pose) {
    let plate = PLATES[1];
    let native_file = check_outputs(native, &[plate]).join(plate);
    let ares_file = check_outputs(ares, &[plate]).join(plate);
    let (native_pose, native_anchors) = plate_pose(&native_file, area, 1);
    let (ares_pose, ares_anchors) = plate_pose(&ares_file, area, 1);
    assert_pose([native_pose], [expected[1]], native);
    assert_eq!(
        native_anchors,
        [expected.map(|pose| pose[2]), expected.map(|pose| pose[3])],
        "{native_file:?}: full stored anchor vectors"
    );
    assert_eq!(
        ares_anchors, native_anchors,
        "{ares_file:?}: full stored anchor vectors"
    );
    assert_pose([ares_pose], [native_pose], ares);
}

fn expected_layout(route: &Route) -> ([&'static str; 4], Pose) {
    match route {
        Route::Larger => (
            LARGER_AREA,
            [[125.0, 120.0, 30.0, 230.0], [125.0, 120.0, 80.0, 90.0]],
        ),
        Route::Saved | Route::Equal | Route::EqualExclusion { .. } | Route::Replacement => (
            SAVED_AREA,
            [[110.0, 110.0, 15.0, 220.0], [110.0, 110.0, 65.0, 80.0]],
        ),
    }
}

fn slice_fixture(
    runner: &OrcaRunner,
    root: &Path,
    route: Route,
    area: [&str; 4],
    (slice_args, model): (&[&str], Option<&[u8]>),
) -> (PathBuf, PathBuf) {
    let native = root.join("native");
    let ares = root.join("ares");
    for directory in [&native, &ares] {
        fs::create_dir(directory).unwrap();
    }
    let name = "retained.3mf";
    let model = model.map(|bytes| ("3D/3dmodel.model", bytes));
    repack_file_with_entry(SOURCE, &native.join(name), model, |settings| {
        settings["wipe_tower_x"] = json!(["15", "65"]);
        settings["wipe_tower_y"] = json!(["220", "80"]);
        if !matches!(route, Route::Saved) {
            write_presets(&native, settings, area, &route);
        }
    });
    fs::copy(native.join(name), ares.join(name)).unwrap();
    if !matches!(route, Route::Saved) {
        for name in ["machine.json", "process.json", "filament.json"] {
            fs::copy(native.join(name), ares.join(name)).unwrap();
        }
    }
    let presets = match route {
        Route::Saved => &[],
        Route::Equal | Route::Larger | Route::EqualExclusion { .. } => REFRESH_ARGS,
        Route::Replacement => &[
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
        ],
    };
    let argv = [
        presets,
        &["--slice"],
        slice_args,
        &["--outputdir", "out", name],
    ]
    .concat();
    fs::write(root.join("argv.txt"), argv.join("\n")).unwrap();
    let (native_output, ares_output) = run_pair(runner, &native, &ares, &argv);
    for (directory, output) in [(&native, &native_output), (&ares, &ares_output)] {
        fs::write(
            directory.join("exit"),
            output.status.code().unwrap().to_string(),
        )
        .unwrap();
        fs::write(directory.join("stdout.log"), &output.stdout).unwrap();
        fs::write(directory.join("stderr.log"), &output.stderr).unwrap();
    }
    assert_pair_succeeded(&native_output, &ares_output, root);
    (native, ares)
}

fn write_presets(
    directory: &Path,
    settings: &serde_json::Map<String, Value>,
    area: [&str; 4],
    route: &Route,
) {
    let mut machine = json!({
        "type": "machine", "name": settings["printer_settings_id"],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "printable_area": area, "bbl_use_printhost": "0", "default_bed_type": "",
        "default_nozzle_volume_type": ["Standard"], "extruder_variant_list": ["Direct Drive Standard"],
        "flashforge_serial_number": "", "group_algo_with_time": "0", "pellet_modded_printer": "0",
        "printer_agent": "", "printer_plugin_config_overrides": "", "printhost_authorization_type": "key",
        "printhost_ssl_ignore_revoke": "0", "thumbnails_format": "PNG"
    });
    for key in [
        "printable_height",
        "printer_model",
        "printer_variant",
        "printer_extruder_id",
        "printer_extruder_variant",
        "machine_start_gcode",
        "machine_end_gcode",
        "machine_pause_gcode",
        "before_layer_change_gcode",
        "layer_change_gcode",
        "default_filament_profile",
    ] {
        if let Some(value) = settings.get(key) {
            machine[key] = value.clone();
        }
    }
    if let Route::EqualExclusion { changed } = route {
        machine["host_type"] = json!("octoprint");
        machine["change_filament_gcode"] = settings["change_filament_gcode"].clone();
        if *changed {
            machine["bed_exclude_area"] = json!(["0x0", "20x0", "20x20", "0x20"]);
        }
    }
    let process = json!({
        "type": "process", "name": settings["print_settings_id"],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "print_extruder_id": settings["print_extruder_id"],
        "print_extruder_variant": settings["print_extruder_variant"],
        "ironing_expansion": "0", "plugins": "", "compatible_printers": settings["print_compatible_printers"]
    });
    let filament = json!({
        "type": "filament", "name": settings["filament_settings_id"][0],
        "from": "system", "instantiation": "true", "version": "2.5.0",
        "filament_id": settings["filament_ids"][0],
        "filament_extruder_variant": settings["filament_extruder_variant"],
        "filament_start_gcode": settings["filament_start_gcode"], "filament_end_gcode": settings["filament_end_gcode"]
    });
    for (kind, value) in [
        ("machine", machine),
        ("process", process),
        ("filament", filament),
    ] {
        fs::write(
            directory.join(format!("{kind}.json")),
            serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
    }
}

fn read_pose(directory: &Path, area: &str) -> Pose {
    let out = check_outputs(directory, &PLATES);
    std::array::from_fn(|plate| plate_pose(&out.join(PLATES[plate]), area, plate).0)
}

fn check_outputs(directory: &Path, plates: &[&str]) -> PathBuf {
    let out = directory.join("out");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{directory:?}");
    let mut names = fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|ext| ext == "gcode")
        })
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names.as_slice(), plates, "{directory:?}");
    out
}

fn selected_plate_gcode(directory: &Path) -> Vec<u8> {
    let plate = PLATES[1];
    let out = check_outputs(directory, &[plate]);
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["plate_index"], 2, "{out:?}");
    fs::read(out.join(plate)).unwrap()
}

fn plate_pose(path: &Path, area: &str, plate: usize) -> ([f64; 4], [[f64; 2]; 2]) {
    let gcode = fs::read_to_string(path).unwrap();
    let ([anchor_x, anchor_y], slots) = plate_config(&gcode, path, area, plate);
    let (_, object) = gcode.split_once("; printing object cube10.stl ").unwrap();
    let [x, y] = inner_wall_center(object);
    ([x, y, anchor_x, anchor_y], slots)
}

fn plate_config(gcode: &str, path: &Path, area: &str, plate: usize) -> ([f64; 2], [[f64; 2]; 2]) {
    for (key, expected) in [
        ("printable_area", area),
        ("bed_shape", area),
        ("printable_height", "250"),
        ("enable_prime_tower", "0"),
    ] {
        let prefix = format!("; {key} = ");
        assert_eq!(
            gcode.lines().find_map(|line| line.strip_prefix(&prefix)),
            Some(expected),
            "{path:?}: {key}"
        );
    }
    let [(anchor_x, x_slots), (anchor_y, y_slots)] = ["; wipe_tower_x = ", "; wipe_tower_y = "]
        .map(|prefix| {
            let settings: Vec<_> = gcode
                .lines()
                .filter_map(|line| line.strip_prefix(prefix))
                .collect();
            let [scalar, vector] = settings.as_slice() else {
                panic!("{path:?}: missing plate-local or full anchor for {prefix}");
            };
            let entries: Vec<_> = vector
                .split(',')
                .map(|entry| entry.parse::<f64>().unwrap())
                .collect();
            assert_eq!(entries.len(), PLATES.len(), "{path:?}: {prefix}");
            let anchor: f64 = scalar.parse().unwrap();
            assert!(
                (anchor - entries[plate]).abs() <= 0.001,
                "{path:?}: {prefix}"
            );
            (anchor, [entries[0], entries[1]])
        });
    ([anchor_x, anchor_y], [x_slots, y_slots])
}

fn inner_wall_center(object: &str) -> [f64; 2] {
    let (_, wall) = object.split_once(";TYPE:Inner wall").unwrap();
    let mut points = Vec::new();
    for motion in wall.lines().filter_map(|line| line.strip_prefix("G1 X")) {
        let mut axes = motion.split_whitespace();
        let x = axes.next().unwrap();
        let y = axes.next().unwrap().strip_prefix('Y').unwrap();
        if !axes.any(|axis| axis.starts_with('E')) {
            break;
        }
        points.push([x, y].map(|value| value.parse::<f64>().unwrap()));
    }
    assert_eq!(
        points.len(),
        4,
        "first inner wall must have four extrusions"
    );
    std::array::from_fn(|axis| {
        let min = points
            .iter()
            .map(|point| point[axis])
            .fold(f64::INFINITY, f64::min);
        let max = points
            .iter()
            .map(|point| point[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(min < max, "missing inner-wall extent");
        min.midpoint(max)
    })
}

fn assert_pose<const N: usize>(actual: [[f64; 4]; N], expected: [[f64; 4]; N], directory: &Path) {
    assert!(
        actual
            .into_iter()
            .flatten()
            .zip(expected.into_iter().flatten())
            .all(|(actual, expected)| (actual - expected).abs() <= 0.001),
        "{directory:?}: placement (center X/Y, anchor X/Y per plate) {actual:?}, expected {expected:?}"
    );
}
