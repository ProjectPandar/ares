//! Whole-G-code parity for `extra_solid_infills` layer patterns on
//! Native-written inputs.
//!
//! Upstream boundary: `utils.cpp:2222-2303` (`check_layer_id_pattern`
//! is a total per-layer predicate: empty tokens are skipped, tokens
//! whose `std::stoi` parsing fails are ignored, and a non-positive
//! interval or count never matches); `PrintObject.cpp:4765-4771`
//! promotes matching internal surfaces to internal solid;
//! `PrintConfig.cpp:3710-3715` defines the key as a free-text
//! string with no range restriction.
//!
//! Ares boundary: `options/infill/extra_solid.rs`
//! (`ExtraSolidInfills::parse_raw`, `matches_layer`) reached from
//! `horizontal_shell_promotion/promote.rs` (`stage_decision`).
//!
//! Inputs are Native-written: each case rewrites only the saved
//! `extra_solid_infills` value in the tracked fixture, exports that
//! archive with Native `--export-3mf`, and slices the exported
//! archive, so every config member is the one Native writes.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Value, json};
use std::fs;

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const PROJECT_SHA256: &str = "95dca79f8de403d14ccb1ce9230776cd5f33c8dfa2a859a4d5091ca222ad98fe";

#[test]
fn extra_solid_infills_zero_pattern_matches_native_public_slicing() {
    compare_exported("0", "extra-solid-zero-");
}

#[test]
fn extra_solid_infills_nonnumeric_pattern_matches_native_public_slicing() {
    compare_exported("abc", "extra-solid-abc-");
}

#[test]
fn extra_solid_infills_list_with_empty_token_matches_native_public_slicing() {
    compare_exported("1,,7", "extra-solid-list-");
}

#[test]
fn extra_solid_infills_zero_count_matches_native_public_slicing() {
    compare_exported("5#0", "extra-solid-zero-count-");
}

#[test]
fn extra_solid_infills_overflow_pattern_matches_native_public_slicing() {
    compare_exported("99999999999999999999", "extra-solid-overflow-");
}

#[test]
fn extra_solid_infills_leading_digits_match_native_public_slicing() {
    compare_exported("5abc", "extra-solid-leading-");
}

#[test]
fn extra_solid_infills_plain_interval_matches_native_public_slicing() {
    compare_exported("5", "extra-solid-plain-");
}

#[test]
fn extra_solid_infills_hash_without_count_matches_native_public_slicing() {
    compare_exported("5#", "extra-solid-hash-");
}

fn compare_exported(pattern: &str, prefix: &str) {
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let repacked = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["extra_solid_infills"], json!(""));
        settings["extra_solid_infills"] = json!(pattern);
        Some(settings.to_string())
    });
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let exported = native_export(&runner, &repacked, prefix);
    let reference = NativeCase::slice(&runner, &exported, prefix);
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

/// Slice-input bytes written by Native `--export-3mf` on a tempdir
/// under the artifact root.
fn native_export(runner: &OrcaRunner, project: &[u8], prefix: &str) -> Vec<u8> {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let exported_path = root.join("exported.3mf");
    fs::write(&input, project).unwrap();
    stages::run(
        runner.bin(),
        [
            "--export-3mf".to_owned(),
            exported_path.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        &root,
    )
    .unwrap();
    fs::read(&exported_path).unwrap()
}
