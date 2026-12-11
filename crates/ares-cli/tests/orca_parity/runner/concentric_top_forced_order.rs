//! Whole-G-code parity for forced top-surface Concentric fill orders.
//!
//! Upstream boundary: `Fill.cpp:1010-1014` projects
//! `top_surface_fill_order` for a Concentric top surface;
//! `FillConcentric.cpp:156-165` stable-sorts the collected Arachne
//! extrusion lines by `inset_idx` for a forced order (no shortest-
//! traverse reorder, `FillConcentric.cpp:193-194`); `FillBase.cpp:200-205`
//! marks the resulting collection `no_sort` so the G-code writer
//! (`GCode.cpp:8999`) preserves its internal order. The collection
//! still participates in the writer's top-level
//! `chain_and_reorder_extrusion_entities` (`GCode.cpp:8989`,
//! `ShortestPath.cpp:1501-1510` -> `chain_extrusion_entities_impl`
//! `:1429-1462`): greedy constrained chaining plus, for the
//! improve=true overload, exact chaining for <=8 entities or local
//! search + nearest-next comparison otherwise.
//!
//! Ares boundary:
//! `crates/ares-core/src/project_slice/group_fills/params/projection.rs:97-108`,
//! `fill_entities/concentric/generate.rs:115-125` (inset sort after
//! bucket flatten), `fill_entities/concentric.rs:161-180,196`
//! (forced per-domain finalize, `can_reverse = false`),
//! `gcode_emit/motion/layer.rs:215-235` (top-level
//! `chain_and_reorder_entities_const`, children kept when `no_sort`),
//! `perimeters/classic/shortest_path/entity_chain.rs:30-110`
//! (chain + improve mirror).
//!
//! The tracked project sets `top_surface_pattern` to
//! `monotonicline`. Each forced case changes only that saved value
//! to `concentric` (Strength page, `Tab.cpp:3167`) and sets
//! `top_surface_fill_order` (adjacent option, `Tab.cpp:3168`) to
//! `inward` or `outward`. The unchanged tracked project is the
//! seeded control (`wall_generator_arachne_matches_complete_output`).
//!
//! This frozen KSR project needs the qualified seeded oracle:
//! uninitialized `; printing object` IDs make official double
//! replay differ, and the official nextest profile excludes this
//! fixture family.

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
fn concentric_top_forced_inward_matches_native_public_slicing() {
    compare_forced("inward", "concentric-top-forced-inward-");
}

#[test]
fn concentric_top_forced_outward_matches_native_public_slicing() {
    compare_forced("outward", "concentric-top-forced-outward-");
}

fn compare_forced(order: &str, prefix: &str) {
    if !crate::runner::seeded_reference_enabled() {
        return;
    }
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let project = rewrite_archive(PROJECT, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        assert_eq!(settings["top_surface_pattern"], json!("monotonicline"));
        settings["top_surface_pattern"] = json!("concentric");
        settings["top_surface_fill_order"] = json!(order);
        Some(settings.to_string())
    });
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let reference = NativeCase::slice(&runner, &project, prefix);
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}
