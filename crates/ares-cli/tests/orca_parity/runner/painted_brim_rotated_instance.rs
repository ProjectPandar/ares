use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const EDGE: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-brim-rotated-instance/rotated-painted.3mf");
const CORNER: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-brim-rotated-instance/rotated-corner.3mf");
const NO_POINTS: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-brim-rotated-instance/rotated-control.3mf");
const UNROTATED: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-brim-rotated-instance/unrotated-control.3mf"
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
fn painted_ear_follows_the_rotated_edge() {
    compare(EDGE, "painted-ear-rotated-edge-", true);
}

#[test]
fn painted_ear_follows_the_rotated_corner() {
    compare(CORNER, "painted-ear-rotated-corner-", true);
}

#[test]
fn rotated_instance_without_points_has_no_brim() {
    compare(NO_POINTS, "painted-ear-rotated-no-points-", false);
}

#[test]
fn unrotated_painted_ear_matches_native() {
    compare(UNROTATED, "painted-ear-unrotated-", true);
}
