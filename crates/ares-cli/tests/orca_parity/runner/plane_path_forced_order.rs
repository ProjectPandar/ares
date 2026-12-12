//! Whole-G-code parity for forced ArchimedeanChords/OctagramSpiral
//! surface fill orders on Native-written inputs.
//!
//! Upstream boundary: `Fill.cpp:1007-1015` projects the forced
//! `fill_order` for center-based patterns on top/bottom surfaces;
//! `FillPlanePath.cpp:179-192` restores the clipped fragments to
//! generated source-path order for a forced order (reversing the
//! list and every fragment for inward) instead of chaining them;
//! `FillBase.cpp:200-205` keeps the collection `no_sort`, already
//! ported by the concentric forced-order slice.
//!
//! Ares boundary: `fill/plane_path.rs` (`PlanePathFillParams` has
//! no fill-order field at base; the density arm always chains),
//! `fill/plane_path/ordering.rs` (chain-only), and
//! `project_slice/fill_entities/plane_path.rs` (adapters never
//! forward `SurfaceFillParams.fill_order`).
//!
//! Inputs are Native-written: each case rewrites the saved
//! `top_surface_pattern`/`top_surface_fill_order` values
//! (Strength page, `Tab.cpp:3167-3168`) in the tracked fixture,
//! exports that archive with Native `--export-3mf`
//! (`OrcaSlicer.cpp:6423-6425`, `:8081`), and slices the exported
//! archive, so every config member is the one Native writes.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Value, json};
use std::fs;

const PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const PROJECT_SHA256: &str = "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";

#[test]
fn plane_path_archimedean_top_default_order_matches_native_public_slicing() {
    compare_exported("archimedeanchords", None, "plane-path-archi-default-");
}

#[test]
fn plane_path_archimedean_top_forced_inward_matches_native_public_slicing() {
    compare_exported("archimedeanchords", Some("inward"), "plane-path-archi-in-");
}

#[test]
fn plane_path_archimedean_top_forced_outward_matches_native_public_slicing() {
    compare_exported(
        "archimedeanchords",
        Some("outward"),
        "plane-path-archi-out-",
    );
}

#[test]
fn plane_path_octagram_top_forced_inward_matches_native_public_slicing() {
    compare_exported("octagramspiral", Some("inward"), "plane-path-octa-in-");
}

#[test]
fn plane_path_octagram_top_forced_outward_matches_native_public_slicing() {
    compare_exported("octagramspiral", Some("outward"), "plane-path-octa-out-");
}

fn compare_exported(pattern: &str, order: Option<&str>, prefix: &str) {
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let repacked = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["top_surface_pattern"], json!("monotonicline"));
        settings["top_surface_pattern"] = json!(pattern);
        if let Some(order) = order {
            settings["top_surface_fill_order"] = json!(order);
        }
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
