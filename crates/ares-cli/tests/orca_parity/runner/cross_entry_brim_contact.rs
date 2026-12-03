use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const COPY_NEAR_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-cross-entry/copy-near-wide.3mf");
const OWNER_NEAR_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-cross-entry/owner-near-wide.3mf");
const COPY_FAR_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-cross-entry/copy-far-wide.3mf");
const COPY_NEAR_NARROW: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-cross-entry/copy-near-narrow.3mf");
const OWNER_NEAR_CLEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-cross-entry/owner-near-clear.3mf");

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
fn another_copy_brim_keeps_the_piece_across_a_wide_notch() {
    compare(COPY_NEAR_WIDE, "cross-entry-brim-copy-near-wide-");
}

#[test]
fn another_objects_brim_keeps_the_piece_across_a_wide_notch() {
    compare(OWNER_NEAR_WIDE, "cross-entry-brim-owner-near-wide-");
}

#[test]
fn a_distant_copy_brim_does_not_keep_the_piece_across_a_wide_notch() {
    compare(COPY_FAR_WIDE, "cross-entry-brim-copy-far-wide-");
}

#[test]
fn brim_keeps_contact_across_a_narrow_notch() {
    compare(COPY_NEAR_NARROW, "cross-entry-brim-copy-near-narrow-");
}

#[test]
fn neighboring_brims_remain_intact_on_a_clear_bed() {
    compare(OWNER_NEAR_CLEAR, "cross-entry-brim-owner-near-clear-");
}
