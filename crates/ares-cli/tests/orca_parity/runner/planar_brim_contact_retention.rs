use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const AUTO_WIDE: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-contact-retention/auto-wide-notch.3mf");
const AUTO_CLEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-contact-retention/auto-no-notch.3mf");
const AUTO_NARROW: &[u8] = include_bytes!(
    "../../../../../tests/parity/planar-brim-contact-retention/auto-narrow-notch.3mf"
);
const OUTER_WIDE: &[u8] = include_bytes!(
    "../../../../../tests/parity/planar-brim-contact-retention/outer-wide-notch.3mf"
);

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
fn automatic_brim_drops_the_piece_across_a_wide_bed_notch() {
    compare(AUTO_WIDE, "planar-brim-contact-auto-wide-");
}

#[test]
fn automatic_brim_remains_intact_without_a_bed_notch() {
    compare(AUTO_CLEAR, "planar-brim-contact-auto-clear-");
}

#[test]
fn automatic_brim_retains_the_piece_across_a_narrow_bed_notch() {
    compare(AUTO_NARROW, "planar-brim-contact-auto-narrow-");
}

#[test]
fn fixed_outer_brim_drops_the_piece_across_a_wide_bed_notch() {
    compare(OUTER_WIDE, "planar-brim-contact-outer-wide-");
}
