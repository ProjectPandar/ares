use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const ZERO_GAP: &[u8] =
    include_bytes!("../../../../../tests/parity/automatic-inner-brim-ears/zero-gap.3mf");
const INNER_EAR: &[u8] =
    include_bytes!("../../../../../tests/parity/automatic-inner-brim-ears/inner-ear-gap.3mf");
const OUTER_ONLY: &[u8] =
    include_bytes!("../../../../../tests/parity/automatic-inner-brim-ears/outer-only-gap.3mf");

fn compare(project: &[u8], prefix: &str, has_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    assert_eq!(native.native.contains(";TYPE:Brim\n"), has_brim);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn zero_gap_brim_ears_match_native() {
    compare(ZERO_GAP, "brim-ears-zero-gap-", true);
}

#[test]
fn nonzero_gap_keeps_the_concave_inner_ear() {
    compare(INNER_EAR, "brim-ears-inner-gap-", true);
}

#[test]
fn outer_only_ears_leave_the_hole_clear_with_a_gap() {
    compare(OUTER_ONLY, "brim-ears-outer-only-gap-", false);
}
