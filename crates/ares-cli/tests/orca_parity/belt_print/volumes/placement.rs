use super::super::run_ares;
use crate::{
    OrcaRunner, golden, native_wall_clock::result_comparison_bytes,
    runner::native_api_cli::NativeCase,
};
use std::fs;

pub(super) fn compare(project: &[u8], prefix: &str, check_native: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt placements require Native OrcaSlicer");
        return;
    };
    let case = NativeCase::slice_live_with_selector(&runner, project, prefix, "1");
    check_native(&case.native);
    let work = &case.root;
    fs::create_dir(work.join("out")).unwrap();
    let result = run_ares(work);
    case.compare(ares_core::GenerationMetadata::default());
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let plate = fs::read(work.join("out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &plate)
        .unwrap_or_else(|error| panic!("{error} in {work:?}"));
    let report = |path| result_comparison_bytes(&fs::read(work.join(path)).unwrap());
    assert_eq!(
        report("out/result.json"),
        report("native/result.json"),
        "{work:?}"
    );
}
