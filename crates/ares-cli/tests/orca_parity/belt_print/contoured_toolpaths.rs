use std::fs;

use super::{ARGS, OrcaRunner, golden, run_ares, stages};

const CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/control.3mf");
const CONTOURED: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/contoured.3mf");

#[test]
fn matches_contoured_belt_toolpaths_and_changes_the_motion_stream() {
    compare_pair(CONTROL, CONTOURED);
}

fn compare_pair(control: &[u8], contoured: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("contoured belt toolpaths require Native OrcaSlicer");
        return;
    };
    let control_output = slice_native(&runner, &format!("{label}-control"), control);
    let contoured_output = slice_native(&runner, &format!("{label}-contoured"), contoured);
    assert_ne!(
        motion_stream(&control_output),
        motion_stream(&contoured_output),
        "Native contouring must change the motion stream"
    );
    compare_ares(&runner, "control", control, &control_output);
    compare_ares(&runner, "contoured", contoured, &contoured_output);
}

fn slice_native(runner: &OrcaRunner, label: &str, project: &[u8]) -> Vec<u8> {
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    fs::create_dir_all(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), project).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    let native = fs::read(work.join("out/plate_1.gcode")).unwrap();
    fs::rename(work.join("out"), work.join("native")).unwrap();
    native
}

fn compare_ares(runner: &OrcaRunner, label: &str, project: &[u8], native: &[u8]) {
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    fs::create_dir(&work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), project).unwrap();
    let result = run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let actual = fs::read(work.join("out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(native, &actual)
        .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}

fn motion_stream(gcode: &[u8]) -> Vec<&[u8]> {
    gcode
        .split(|&byte| byte == b'\n')
        .filter(|line| {
            line.starts_with(b"G0 ")
                || line.starts_with(b"G1 ")
                || line.starts_with(b"G2 ")
                || line.starts_with(b"G3 ")
        })
        .collect()
}
