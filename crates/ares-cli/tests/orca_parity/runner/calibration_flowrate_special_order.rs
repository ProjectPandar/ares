//! Whole-G-code parity for the flow-rate calibration top-surface special order
//! (`FillBase.cpp:197-225`, `FillPlanePath.cpp:156-194`).
//!
//! The tracked MK4 project is rewritten in memory with the saved object
//! metadata `calib_flowrate_topinfill_special_order=1` and a selected
//! `top_surface_pattern` / `top_surface_fill_order`, exported with Native
//! `--export-3mf`, and the exported archive is sliced by both Native and Ares.

use super::{
    OrcaRunner, native_api_cli::NativeCase, native_api_cli::sha,
    profile_entry::plater_archive::rewrite_archive, stages,
};
use serde_json::{Value, json};
use std::fs;

const MK4_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const MK4_PROJECT_SHA256: &str = "95dca79f8de403d14ccb1ce9230776cd5f33c8dfa2a859a4d5091ca222ad98fe";

#[test]
fn flowrate_top_rectilinear_special_order_matches_native() {
    compare_exported("rectilinear", None, true, "flowrate-top-rect-");
}

#[test]
fn flowrate_top_rectilinear_without_flag_matches_native() {
    compare_exported("rectilinear", None, false, "flowrate-top-rect-control-");
}

#[test]
fn flowrate_top_archimedean_special_order_matches_native() {
    compare_exported("archimedeanchords", None, true, "flowrate-top-archi-");
}

#[test]
fn flowrate_top_archimedean_forced_inward_matches_native() {
    compare_exported(
        "archimedeanchords",
        Some("inward"),
        true,
        "flowrate-top-archi-in-",
    );
}

fn compare_exported(pattern: &str, order: Option<&str>, flag: bool, prefix: &str) {
    assert_eq!(sha(MK4_PROJECT), MK4_PROJECT_SHA256);
    let repacked = rewrite_archive(MK4_PROJECT, |member, text| match member {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            assert_eq!(settings["top_surface_pattern"], json!("monotonicline"));
            assert_eq!(settings["top_surface_fill_order"], json!("default"));
            settings["top_surface_pattern"] = json!(pattern);
            if let Some(order) = order {
                settings["top_surface_fill_order"] = json!(order);
            }
            Some(settings.to_string())
        }
        "Metadata/model_settings.config" if flag => {
            let anchor = "<metadata key=\"extruder\" value=\"1\"/>";
            assert_eq!(text.matches(anchor).count(), 1);
            Some(text.replace(
                anchor,
                "<metadata key=\"extruder\" value=\"1\"/>\n    \
                 <metadata key=\"calib_flowrate_topinfill_special_order\" value=\"1\"/>",
            ))
        }
        _ => None,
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
