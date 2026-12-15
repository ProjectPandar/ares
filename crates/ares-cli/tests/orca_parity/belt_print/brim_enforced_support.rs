use std::fs;

use crate::{
    OrcaRunner, golden,
    runner::{repo_root, stages},
};

const BOTH: &str = "auto-brim-on-both-plates.3mf";
const FIRST: &str = "auto-brim-on-first-plate.3mf";
const SECOND: &str = "auto-brim-on-second-plate.3mf";

#[test]
fn both_auto_select_first_plate() {
    compare(BOTH, 1);
}

#[test]
fn both_auto_select_second_plate() {
    compare(BOTH, 2);
}

#[test]
fn both_auto_slice_all_plates() {
    compare(BOTH, 0);
}

#[test]
fn auto_then_outer_select_first_plate() {
    compare(FIRST, 1);
}

#[test]
fn auto_then_outer_select_second_plate() {
    compare(FIRST, 2);
}

#[test]
fn auto_then_outer_slice_all_plates() {
    compare(FIRST, 0);
}

#[test]
fn outer_then_auto_select_first_plate() {
    compare(SECOND, 1);
}

#[test]
fn outer_then_auto_select_second_plate() {
    compare(SECOND, 2);
}

#[test]
fn outer_then_auto_slice_all_plates() {
    compare(SECOND, 0);
}

fn compare(fixture: &str, selector: u8) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt brim clearance requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let source = repo_root()
        .join("tests/parity/belt-brim-fallback")
        .join(fixture);
    stages::run_live(
        runner.bin(),
        ["--export-3mf", "saved.3mf", source.to_str().unwrap()].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();

    let out = work.join("out");
    let native = work.join("native");
    let selection = selector.to_string();
    let args = ["--slice", &selection, "--outputdir", "out", "saved.3mf"];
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
    let result = super::run_ares_with_args(work, &args);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );

    let mut differences = Vec::new();
    for plate in 1..=2 {
        let file = format!("plate_{plate}.gcode");
        if selector != 0 && selector != plate {
            assert!(!native.join(&file).exists() && !out.join(&file).exists());
            continue;
        }
        let expected = fs::read(native.join(&file)).unwrap();
        let actual = fs::read(out.join(&file)).unwrap();
        let text = std::str::from_utf8(&expected).unwrap();
        assert!(text.contains(";TYPE:Brim") && text.contains(";TYPE:Support interface"));
        if let Err(error) = golden::compare_ordered_bytes_generator_only(&expected, &actual) {
            differences.push(format!("{file} {error}"));
        }
    }
    assert!(
        differences.is_empty(),
        "{work:?}\n{}",
        differences.join("\n")
    );
}
