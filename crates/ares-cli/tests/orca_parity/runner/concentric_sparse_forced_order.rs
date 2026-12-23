//! Whole-G-code parity for forced fill order on sparse Concentric fills.
//!
//! Upstream boundary: `Fill.cpp:1008-1014` projects
//! `top_surface_fill_order`/`bottom_surface_fill_order` onto center-based
//! surfaces (and the value leaks to later surfaces in the layer group),
//! `FillConcentric.cpp:196-200` routes sparse thick-polylines Concentric
//! through the classic `Polylines` overload, and
//! `FillConcentric.cpp:82-84` reverses the unioned rings for `Outward`
//! before the nearest-point split (`:86-92`), changing both ring order
//! and each ring's start point. `FillBase.cpp:200-205,221-223` keeps the
//! forced-order collection `no_sort`.
//!
//! Ares boundary: `fill/concentric_sparse.rs` (classic port),
//! `project_slice/fill_entities/concentric.rs` (sparse branch), and
//! `project_slice/group_fills/params/projection.rs`.
//!
//! Inputs are Native-written: each case rewrites only the relevant saved
//! options in the tracked fixture, exports that archive with Native
//! `--export-3mf`, and slices the exported archive, so every config
//! member is the one Native writes.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Map, Value, json};
use std::fs;

const PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const PROJECT_SHA256: &str = "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";

#[test]
fn concentric_sparse_top_inward_control_matches_native_public_slicing() {
    compare_exported(
        &[
            ("top_surface_pattern", json!("concentric")),
            ("top_surface_density", json!("50%")),
            ("top_surface_fill_order", json!("inward")),
        ],
        "concentric-sparse-top-in-",
    );
}

#[test]
fn concentric_sparse_top_outward_matches_native_public_slicing() {
    compare_exported(
        &[
            ("top_surface_pattern", json!("concentric")),
            ("top_surface_density", json!("50%")),
            ("top_surface_fill_order", json!("outward")),
        ],
        "concentric-sparse-top-out-",
    );
}

#[test]
fn concentric_sparse_bottom_outward_matches_native_public_slicing() {
    compare_exported(
        &[
            ("bottom_surface_pattern", json!("concentric")),
            ("bottom_surface_density", json!("50%")),
            ("bottom_surface_fill_order", json!("outward")),
        ],
        "concentric-sparse-bottom-out-",
    );
}

#[test]
fn concentric_sparse_leaked_outward_matches_native_public_slicing() {
    compare_exported(
        &[
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
            ("top_surface_pattern", json!("concentric")),
            ("top_surface_fill_order", json!("outward")),
        ],
        "concentric-sparse-leak-out-",
    );
}

#[test]
fn concentric_sparse_leaked_outward_multiline_matches_native_public_slicing() {
    compare_exported(
        &[
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
            ("top_surface_pattern", json!("concentric")),
            ("top_surface_fill_order", json!("outward")),
            ("fill_multiline", json!("2")),
        ],
        "concentric-sparse-leak-out-ml2-",
    );
}

fn compare_exported(edits: &[(&str, Value)], prefix: &str) {
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let repacked = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Map<String, Value> = serde_json::from_str(text).unwrap();
        for (key, value) in edits {
            settings.insert((*key).to_owned(), value.clone());
        }
        Some(Value::Object(settings).to_string())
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
