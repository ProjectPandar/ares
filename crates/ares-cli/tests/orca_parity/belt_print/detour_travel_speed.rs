use std::fs;

use crate::{OrcaRunner, golden, runner::stages};

const ALONG_REVERSE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/along-reverse.3mf");
const MULTIPART: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-multipart-five-slots-slot5.3mf"
);

#[test]
fn detour_travel_speed_matches_native_on_along_reverse() {
    compare("belt-detour-speed-along-reverse", ALONG_REVERSE, "50%");
}

#[test]
fn detour_travel_speed_matches_native_on_multipart() {
    compare("belt-detour-speed-multipart", MULTIPART, "50%");
}

#[test]
fn detour_travel_speed_matches_native_with_initial_speed_thirty() {
    compare("belt-detour-speed-thirty", ALONG_REVERSE, "30");
}

fn compare(label: &str, input: &[u8], speed: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt detour travel speed requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(label);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let args = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--reduce-crossing-wall=1".to_owned(),
        format!("--initial-layer-travel-speed={speed}"),
        "input.3mf".to_owned(),
    ];
    stages::run(runner.bin(), args.clone(), stages::Stage::Slice, &work).unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let borrowed = args.iter().map(String::as_str).collect::<Vec<_>>();
    let result = super::run_ares_with_args(&work, &borrowed);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &actual)
        .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}
