//! Whole-G-code parity for sparse Concentric rings with `seam_gap = 0%`.
//!
//! Upstream boundary: `FillConcentric.cpp:196-200` routes sparse Concentric
//! through the classic overload; `Polyline.cpp:61-65` leaves the ring
//! closed at `clip_end(0)`; `FillBase.cpp:207-210` calls `variable_width`,
//! which wraps a closed run in `ExtrusionLoop` (`VariableWidth.cpp:238-239`);
//! `GCode.cpp:8543-8549` splits non-perimeter loops nearest the nozzle.
//!
//! Ares boundary: `fill_entities/concentric.rs` sparse branch, which
//! previously emitted every ring as `FillExtrusionEntity::Path`.
//!
//! Inputs are Native-written: each case rewrites only the relevant saved
//! options in the tracked fixture, exports that archive with Native
//! `--export-3mf`, and slices the exported archive.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Map, Value, json};
use std::fs;

const WALL_PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const WALL_PROJECT_SHA256: &str =
    "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";
const CUBE_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/honeycomb-anchoring-zaa/top6-disabled-flag1.3mf");
const CUBE_PROJECT_SHA256: &str =
    "662a314cc90f2a83c3a79de9e4c742b7bc29cd6eea30975bded1e1037079fbd7";

#[test]
fn concentric_sparse_gap_zero_matches_native_public_slicing() {
    compare_exported(
        WALL_PROJECT,
        WALL_PROJECT_SHA256,
        &[
            ("seam_gap", json!("0%")),
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
        ],
        "concentric-sparse-gap0-",
    );
}

#[test]
fn concentric_sparse_gap_zero_control_gap_ten_matches_native_public_slicing() {
    compare_exported(
        WALL_PROJECT,
        WALL_PROJECT_SHA256,
        &[
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
        ],
        "concentric-sparse-gap10-",
    );
}

#[test]
fn concentric_sparse_gap_zero_forced_outward_matches_native_public_slicing() {
    compare_exported(
        WALL_PROJECT,
        WALL_PROJECT_SHA256,
        &[
            ("seam_gap", json!("0%")),
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
            ("top_surface_pattern", json!("concentric")),
            ("top_surface_fill_order", json!("outward")),
        ],
        "concentric-sparse-gap0-out-",
    );
}

#[test]
fn concentric_sparse_gap_zero_multiline_matches_native_public_slicing() {
    compare_exported(
        WALL_PROJECT,
        WALL_PROJECT_SHA256,
        &[
            ("seam_gap", json!("0%")),
            ("sparse_infill_pattern", json!("concentric")),
            ("sparse_infill_density", json!("50%")),
            ("fill_multiline", json!("2")),
        ],
        "concentric-sparse-gap0-ml2-",
    );
}

#[test]
fn concentric_sparse_gap_zero_cube_matches_native_public_slicing() {
    compare_exported(
        CUBE_PROJECT,
        CUBE_PROJECT_SHA256,
        &[
            ("bottom_surface_pattern", json!("rectilinear")),
            ("fill_multiline", json!("1")),
            ("internal_solid_infill_pattern", json!("rectilinear")),
            ("seam_gap", json!("0%")),
            ("sparse_infill_density", json!("50%")),
            ("sparse_infill_pattern", json!("concentric")),
            ("top_surface_pattern", json!("rectilinear")),
            ("zaa_dont_alternate_fill_direction", json!("0")),
        ],
        "concentric-sparse-gap0-cube-",
    );
}

fn compare_exported(project: &[u8], project_sha: &str, edits: &[(&str, Value)], prefix: &str) {
    assert_eq!(sha(project), project_sha);
    let repacked = rewrite_archive(project, |member, text| {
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
