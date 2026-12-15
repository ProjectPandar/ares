use std::{fs, path::Path, process::Command};

use serde_json::Value;

use crate::{
    OrcaRunner, golden,
    runner::{repo_root, stages},
};

const TWO_PLATES: &str = "print-bed-two-plates.3mf";

#[test]
fn second_plate_wipes_from_the_actual_tower_exit() {
    compare(TWO_PLATES, 2, true);
}

#[test]
fn first_plate_preserves_the_tower_exit_wipe() {
    compare("print-bed-multi-used.3mf", 1, true);
}

#[test]
fn second_plate_without_a_tower_matches_native() {
    compare(TWO_PLATES, 2, false);
}

fn compare(project: &str, plate: u8, tower: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Type1 tower exit requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let source = repo_root().join("tests/parity/validation").join(project);
    // GCode.cpp:1513–1538. The X2D change script leaves X unset on the avoidance route.
    let option = if tower {
        "--prime-tower-skip-points=0"
    } else {
        "--enable-prime-tower=0"
    };
    stages::run_live(
        runner.bin(),
        [
            "--export-3mf",
            "saved.3mf",
            option,
            source.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();

    let out = work.join("out");
    let native = work.join("native");
    let selector = plate.to_string();
    let args = ["--slice", &selector, "--outputdir", "out", "saved.3mf"];
    fs::create_dir(&out).unwrap();
    stages::run_live(
        runner.bin(),
        args.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    fs::rename(&out, &native).unwrap();
    fs::create_dir(&out).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "Ares exited {status} in {work:?}");
    for dir in [&native, &out] {
        assert_eq!(fs::read_dir(dir).unwrap().count(), 2, "{dir:?}");
    }
    assert_eq!(report(&native), report(&out), "{work:?}");

    let file = format!("plate_{plate}.gcode");
    let expected = fs::read(native.join(&file)).unwrap();
    let actual = fs::read(out.join(&file)).unwrap();
    let text = std::str::from_utf8(&expected).unwrap();
    if tower {
        assert!(text.contains("; enable_prime_tower = 1\n"));
        assert!(text.contains("; prime_tower_skip_points = 0\n"));
        assert_first_exit_wipe(text);
    } else {
        assert!(text.contains("; enable_prime_tower = 0\n"));
        assert!(!text.contains("; WIPE_TOWER_START\n"));
    }
    golden::compare_ordered_bytes_generator_only(&expected, &actual)
        .unwrap_or_else(|error| panic!("{work:?}\n{error}"));
}

fn report(dir: &Path) -> Value {
    let mut result: Value =
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
    // OrcaSlicer.cpp:553–569 records elapsed seconds for the job and the selected plate.
    for field in ["prepare_time", "export_time"] {
        assert!(result[field].take().is_u64());
    }
    let plates = result["sliced_plates"].as_array_mut().unwrap();
    assert_eq!(plates.len(), 1);
    for field in ["sliced_time", "sliced_time_with_cache"] {
        assert!(plates[0][field].take().is_u64());
    }
    result
}

fn assert_first_exit_wipe(gcode: &str) {
    let (before_change, _) = gcode.split_once("; CP TOOLCHANGE START\n").unwrap();
    let (_, exit) = before_change.split_once("; WIPE_TOWER_END\n").unwrap();
    let (wipe, _) = exit.split_once("; WIPE_END\n").unwrap();
    let mut lines = wipe.lines().filter(|line| !line.is_empty());
    assert!(lines.next().unwrap().starts_with("G1 E-"));
    assert_eq!(lines.next(), Some("; WIPE_START"));
    assert!(
        lines.any(|line| {
            line.starts_with("G1 X") && line.contains(" Y") && line.contains(" E-")
        })
    );
}
