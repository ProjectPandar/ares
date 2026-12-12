//! Whole-G-code parity for zigzag-family sparse anchoring at
//! `fill_multiline >= 2` on Native-written inputs.
//!
//! Upstream boundary: `FillRectilinear.cpp:3491-3501` dispatches
//! on `params.pattern`; the anchoring params
//! (`Fill.cpp:1646-1668`) never assign it, so it keeps the
//! `ipRectilinear` default (`FillBase.hpp:109`) and the zigzag
//! family takes `fill_surface_by_multilines` for anchoring at
//! multiline >= 2, while emit (`Fill.cpp:1449` assigns the
//! configured pattern) stays on by-lines.
//!
//! Ares boundary:
//! `prepare_infill/bridge_over_infill/sparse_anchoring/linear.rs`
//! dispatches anchoring on the configured pattern, so its
//! anchoring lines ignore multiline for this family.
//!
//! Inputs are Native-written: each case rewrites the saved
//! `sparse_infill_pattern` and `fill_multiline` values in the
//! tracked fixture, exports that archive with Native
//! `--export-3mf` (`OrcaSlicer.cpp:6423-6425`, `:8081`), and
//! slices the exported archive, so every config member is the
//! one Native writes.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Value, json};
use std::fs;

const MK4_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const MK4_PROJECT_SHA256: &str = "95dca79f8de403d14ccb1ce9230776cd5f33c8dfa2a859a4d5091ca222ad98fe";
const ARACHNE_PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const ARACHNE_PROJECT_SHA256: &str =
    "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";

#[test]
fn zigzag_sparse_multiline2_anchor_matches_native_public_slicing() {
    compare_exported(
        MK4_PROJECT,
        MK4_PROJECT_SHA256,
        "zigzag",
        "2",
        "zigzag-mk4-ml2-",
    );
}

#[test]
fn crosszag_sparse_multiline2_anchor_matches_native_public_slicing() {
    compare_exported(
        MK4_PROJECT,
        MK4_PROJECT_SHA256,
        "crosszag",
        "2",
        "crosszag-mk4-ml2-",
    );
}

#[test]
fn lockedzag_sparse_multiline2_anchor_matches_native_public_slicing() {
    compare_exported(
        MK4_PROJECT,
        MK4_PROJECT_SHA256,
        "lockedzag",
        "2",
        "lockedzag-mk4-ml2-",
    );
}

#[test]
fn crosszag_sparse_multiline3_anchor_matches_native_public_slicing() {
    compare_exported(
        MK4_PROJECT,
        MK4_PROJECT_SHA256,
        "crosszag",
        "3",
        "crosszag-mk4-ml3-",
    );
}

#[test]
fn crosszag_sparse_multiline2_arachne_anchor_matches_native_public_slicing() {
    compare_exported(
        ARACHNE_PROJECT,
        ARACHNE_PROJECT_SHA256,
        "crosszag",
        "2",
        "crosszag-arachne-ml2-",
    );
}

#[test]
fn zigzag_sparse_multiline1_control_matches_native_public_slicing() {
    compare_exported(
        MK4_PROJECT,
        MK4_PROJECT_SHA256,
        "zigzag",
        "1",
        "zigzag-mk4-ml1-",
    );
}

#[test]
fn crosszag_sparse_multiline1_arachne_control_matches_native_public_slicing() {
    compare_exported(
        ARACHNE_PROJECT,
        ARACHNE_PROJECT_SHA256,
        "crosszag",
        "1",
        "crosszag-arachne-ml1-",
    );
}

fn compare_exported(
    project: &[u8],
    project_sha256: &str,
    pattern: &str,
    multiline: &str,
    prefix: &str,
) {
    assert_eq!(sha(project), project_sha256);
    let repacked = rewrite_archive(project, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["sparse_infill_pattern"], json!("crosshatch"));
        assert_eq!(settings["fill_multiline"], json!("1"));
        settings["sparse_infill_pattern"] = json!(pattern);
        settings["fill_multiline"] = json!(multiline);
        Some(settings.to_string())
    });
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let exported = native_export(&runner, &repacked, prefix);
    let reference = NativeCase::slice(&runner, &exported, prefix);
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

/// Slice-input bytes written by Native `--export-3mf`
/// (`OrcaSlicer.cpp:6423-6425` records the option, `:8081` calls
/// `export_project`), on a tempdir under the artifact root.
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
