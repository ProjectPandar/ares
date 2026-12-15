use super::{super::run_ares, stock_multipart_slots::uses_only_slot};
use crate::{
    OrcaRunner, golden, native_wall_clock::result_comparison_bytes,
    runner::native_api_cli::NativeCase,
};
use std::fs;

#[test]
fn prints_two_single_part_objects_using_only_the_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-two-slots.3mf"
    ));
}

#[test]
fn prints_a_multipart_object_beside_a_single_part_using_only_the_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-multipart-two-slots.3mf"
    ));
}

fn compare(project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt objects require Native OrcaSlicer");
        return;
    };
    let case = NativeCase::slice_live_with_selector(&runner, project, "belt-distinct-", "1");
    uses_only_slot(&case.native, 0, 2);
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
