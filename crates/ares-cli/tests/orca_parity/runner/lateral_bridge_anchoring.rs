//! Whole-G-code parity for lateral sparse infill anchoring of
//! internal bridges on Native-written inputs.
//!
//! Upstream boundary: `PrintObject.cpp:789` runs
//! `bridge_over_infill()`; `Fill.cpp:1561-1690` generates the
//! sparse lines used for anchoring with the pattern's own Fill;
//! `FillRectilinear.cpp:3550-3566` and `:3652-3711` reverse
//! every lateral polyline on odd layers inside `fill_surface`.
//!
//! Ares boundary:
//! `prepare_infill/bridge_over_infill/sparse_anchoring/arms_tail.rs`
//! lateral arms generate the anchoring lines through the
//! generic multiline fill without the odd-layer reversal.
//!
//! Inputs are Native-written: each case rewrites the saved
//! `sparse_infill_pattern` value (Strength page pattern enum,
//! `PrintConfig.cpp:3829-3830`) in the tracked fixture, exports
//! that archive with Native `--export-3mf`
//! (`OrcaSlicer.cpp:6423-6425`, `:8081`), and slices the
//! exported archive, so every config member is the one Native
//! writes.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Value, json};
use std::fs;

const IRONING_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/concentric-ironing-order/project.3mf");
const IRONING_PROJECT_SHA256: &str =
    "7143117d16ff40c408a30ecaba3abf504aa22aa64cd777b399834ff1d464dc6c";
const ARACHNE_PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const ARACHNE_PROJECT_SHA256: &str =
    "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";

#[test]
fn lateral_lattice_sparse_infill_matches_native_public_slicing() {
    compare_exported(
        IRONING_PROJECT,
        IRONING_PROJECT_SHA256,
        "lateral-lattice",
        "lateral-lattice-ci-",
    );
}

#[test]
fn lateral_honeycomb_sparse_infill_matches_native_public_slicing() {
    compare_exported(
        IRONING_PROJECT,
        IRONING_PROJECT_SHA256,
        "lateral-honeycomb",
        "lateral-honeycomb-ci-",
    );
}

#[test]
fn lateral_lattice_sparse_infill_arachne_matches_native_public_slicing() {
    compare_exported(
        ARACHNE_PROJECT,
        ARACHNE_PROJECT_SHA256,
        "lateral-lattice",
        "lateral-lattice-arachne-",
    );
}

#[test]
fn lateral_honeycomb_sparse_infill_arachne_matches_native_public_slicing() {
    compare_exported(
        ARACHNE_PROJECT,
        ARACHNE_PROJECT_SHA256,
        "lateral-honeycomb",
        "lateral-honeycomb-arachne-",
    );
}

#[test]
fn crosshatch_sparse_infill_control_matches_native_public_slicing() {
    compare_exported(
        IRONING_PROJECT,
        IRONING_PROJECT_SHA256,
        "crosshatch",
        "crosshatch-ci-control-",
    );
}

fn compare_exported(project: &[u8], project_sha256: &str, pattern: &str, prefix: &str) {
    assert_eq!(sha(project), project_sha256);
    let repacked = rewrite_archive(project, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["sparse_infill_pattern"], json!("crosshatch"));
        settings["sparse_infill_pattern"] = json!(pattern);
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
