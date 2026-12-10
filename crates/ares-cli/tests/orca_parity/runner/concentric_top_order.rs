//! Whole-G-code parity for the top-surface Concentric fill order.
//!
//! Upstream boundary: `Fill.cpp:1010-1014` projects
//! `top_surface_fill_order` for a Concentric top surface, and
//! `FillConcentric.cpp:146-194` rotates each closed loop to the junction
//! nearest the previous end, clips ends, and applies
//! `reorder_by_shortest_traverse` (`ShortestPath.hpp:41-55`) for the
//! default order.
//!
//! Ares boundary:
//! `crates/ares-core/src/project_slice/group_fills/params/projection.rs:97-108`
//! and `fill_entities/concentric/finalize.rs:10-40`.
//!
//! The tracked project sets `top_surface_pattern` to `monotonicline`.
//! The concentric case changes only that saved value to `concentric`
//! (Strength page, `Tab.cpp:3167`); the fill order keeps its saved
//! default. The unchanged tracked project is the control.
//!
//! The wide-line case also sets `top_surface_line_width` to `1.1`. The
//! wider line shrinks the offset top surface into many domains, so the
//! per-expolygon reorder in `FillBase.cpp:157-159` and
//! `FillConcentric.cpp:193-194` runs over the accumulated output after
//! every domain, and a single reorder at the end emits a different loop
//! order on a multi-domain surface.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive,
};
use serde_json::{Value, json};

const PROJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const PROJECT_SHA256: &str = "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";

#[test]
fn tracked_top_pattern_matches_native_public_slicing() {
    compare(PROJECT, "concentric-top-control-");
}

#[test]
fn concentric_top_surface_matches_native_public_slicing() {
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let project = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["top_surface_pattern"], json!("monotonicline"));
        settings["top_surface_pattern"] = json!("concentric");
        Some(settings.to_string())
    });
    compare(&project, "concentric-top-");
}

#[test]
fn concentric_top_surface_wide_line_matches_native_public_slicing() {
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let project = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["top_surface_pattern"], json!("monotonicline"));
        settings["top_surface_pattern"] = json!("concentric");
        settings["top_surface_line_width"] = json!("1.1");
        Some(settings.to_string())
    });
    compare(&project, "concentric-top-wide-");
}

fn compare(project: &[u8], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Concentric top order requires a Native oracle");
        return;
    };
    let reference = NativeCase::slice(&runner, project, prefix);
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}
