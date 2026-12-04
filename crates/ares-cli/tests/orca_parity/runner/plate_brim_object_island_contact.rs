use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const ZERO_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/zero-near-wide.3mf");
const NONE_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/none-near-wide.3mf");
const ZERO_FAR: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/zero-far-wide.3mf");
const ZERO_CLEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/zero-near-clear.3mf");
const ZERO_NARROW: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/zero-near-narrow.3mf");
const SINGLE_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-plate-islands/single-wide.3mf");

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
fn zero_width_neighbor_keeps_the_piece_across_a_wide_notch() {
    compare(ZERO_WIDE, "brim-plate-islands-zero-near-wide-");
}

#[test]
fn neighbor_without_brim_keeps_the_piece_across_a_wide_notch() {
    compare(NONE_WIDE, "brim-plate-islands-none-near-wide-");
}

#[test]
fn distant_model_does_not_keep_the_piece_across_a_wide_notch() {
    compare(ZERO_FAR, "brim-plate-islands-zero-far-wide-");
}

#[test]
fn nearby_model_does_not_disturb_brim_on_a_clear_bed() {
    compare(ZERO_CLEAR, "brim-plate-islands-zero-near-clear-");
}

#[test]
fn brim_keeps_contact_across_a_narrow_notch() {
    compare(ZERO_NARROW, "brim-plate-islands-zero-near-narrow-");
}

#[test]
fn wide_notch_piece_without_a_neighbor_is_dropped() {
    compare(SINGLE_WIDE, "brim-plate-islands-single-wide-");
}
