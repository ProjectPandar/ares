use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const ZERO_NEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/zero-near.3mf");
const NONE_NEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/none-near.3mf");
const ZERO_NEAR_GAP: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/zero-near-gap.3mf");
const NONE_NEAR_GAP: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/none-near-gap.3mf");
const ZERO_FAR: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/zero-far.3mf");
const NONE_FAR: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/none-far.3mf");
const ABSENT: &[u8] =
    include_bytes!("../../../../../tests/parity/disabled-neighbor-brim-mask/absent.3mf");

fn compare(project: &[u8], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    let first_layer_has_brim = native
        .native
        .lines()
        .skip_while(|line| *line != ";Z:0.2")
        .skip(1)
        .take_while(|line| !line.starts_with(";Z:"))
        .any(|line| line == ";TYPE:Brim");
    assert!(first_layer_has_brim);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn zero_width_neighbor_clips_the_emitting_brim() {
    compare(ZERO_NEAR, "disabled-brim-mask-zero-near-");
}

#[test]
fn neighbor_without_brim_clips_the_emitting_brim() {
    compare(NONE_NEAR, "disabled-brim-mask-none-near-");
}

#[test]
fn zero_width_neighbor_clips_with_its_configured_model_gap() {
    compare(ZERO_NEAR_GAP, "disabled-brim-mask-zero-gap-");
}

#[test]
fn neighbor_without_brim_clips_with_its_configured_model_gap() {
    compare(NONE_NEAR_GAP, "disabled-brim-mask-none-gap-");
}

#[test]
fn distant_zero_width_neighbor_leaves_the_emitting_brim_intact() {
    compare(ZERO_FAR, "disabled-brim-mask-zero-far-");
}

#[test]
fn distant_neighbor_without_brim_leaves_the_emitting_brim_intact() {
    compare(NONE_FAR, "disabled-brim-mask-none-far-");
}

#[test]
fn lone_object_keeps_its_full_outer_brim() {
    compare(ABSENT, "disabled-brim-mask-absent-");
}
