use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const SMALL_WIDTH: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-brim-small-positive-width/painted-width-point-one.3mf"
);
const WIDE: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-brim-small-positive-width/painted-width-four.3mf"
);
const NO_POINTS: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-brim-small-positive-width/empty-width-point-one.3mf"
);

fn compare(project: &[u8], prefix: &str, has_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    assert_eq!(native.native.contains(";TYPE:Brim\n"), has_brim);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn small_positive_width_keeps_the_painted_ear() {
    compare(SMALL_WIDTH, "painted-ear-small-width-", true);
}

#[test]
fn painted_ear_at_four_millimeters_matches_native() {
    compare(WIDE, "painted-ear-wide-", true);
}

#[test]
fn small_positive_width_without_points_has_no_brim() {
    compare(NO_POINTS, "painted-ear-no-points-", false);
}
