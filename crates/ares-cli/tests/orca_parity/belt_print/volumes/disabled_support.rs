use super::{super::organic_support::matches_reference, stock_multipart_slots::uses_only_slot};
use crate::{
    OrcaRunner, native_wall_clock::result_comparison_bytes, runner::native_api_cli::NativeCase,
};
use std::fs;

#[tokio::test]
async fn prints_the_plain_part_with_an_unused_second_filament() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-support-off-plain.3mf"
    ))
    .await;
}

#[tokio::test]
async fn ignores_a_support_blocker_with_an_unused_second_filament() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-support-off-blocker.3mf"
    ))
    .await;
}

#[tokio::test]
async fn ignores_a_support_enforcer_with_an_unused_second_filament() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-support-off-enforcer.3mf"
    ))
    .await;
}

async fn compare(project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt support annotations require Native OrcaSlicer");
        return;
    };
    let case = NativeCase::slice_live_with_selector(&runner, project, "belt-support-off-", "1");
    uses_only_slot(&case.native, 0, 2);
    assert!(!case.native.contains(";TYPE:Support"));
    fs::create_dir(case.root.join("out")).unwrap();
    matches_reference(&case.native, &case.root, project).await;
    let report = |path| result_comparison_bytes(&fs::read(case.root.join(path)).unwrap());
    assert_eq!(
        report("out/result.json"),
        report("native/result.json"),
        "{:?}",
        case.root
    );
}
