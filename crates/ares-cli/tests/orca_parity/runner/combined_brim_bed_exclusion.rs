use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const COMBINED_NOTCH: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/combined-notch.3mf");
const UNCOMBINED_NOTCH: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/uncombined-notch.3mf");
const COMBINED_CLEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/combined-clear.3mf");
const UNCOMBINED_CLEAR: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/uncombined-clear.3mf");
const COMBINED_WINDOW: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/combined-window.3mf");
const UNCOMBINED_WINDOW: &[u8] =
    include_bytes!("../../../../../tests/parity/combined-brim-bed-exclusion/uncombined-window.3mf");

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
fn combined_brim_respects_a_bed_edge_notch() {
    compare(COMBINED_NOTCH, "combine-bed-exclusion-on-notch-");
}

#[test]
fn uncombined_brim_respects_a_bed_edge_notch() {
    compare(UNCOMBINED_NOTCH, "combine-bed-exclusion-off-notch-");
}

#[test]
fn combined_brim_keeps_its_full_outline_on_a_clear_bed() {
    compare(COMBINED_CLEAR, "combine-bed-exclusion-on-clear-");
}

#[test]
fn uncombined_brim_keeps_its_full_outline_on_a_clear_bed() {
    compare(UNCOMBINED_CLEAR, "combine-bed-exclusion-off-clear-");
}

#[test]
fn combined_brim_is_unchanged_by_an_inactive_interior_window() {
    compare(COMBINED_WINDOW, "combine-bed-exclusion-on-window-");
}

#[test]
fn uncombined_brim_is_unchanged_by_an_inactive_interior_window() {
    compare(UNCOMBINED_WINDOW, "combine-bed-exclusion-off-window-");
}
