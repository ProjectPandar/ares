use super::{
    OrcaRunner, anchoring_zaa::sparse_infill_options::extrusion_xy, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};

const CANTILEVER: &[u8] =
    include_bytes!("../../../../../tests/parity/organic-support-first-layer/k1-no-raft.3mf");

#[test]
fn normal_support_on_a_level_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Normal-support plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    assert!(!extrusion_xy(&level.native, "Support").is_empty());
    level.compare(metadata());
}

#[test]
fn plate_y_tilt_removes_normal_support_from_the_cantilever() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Normal-support plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    let tilted = native(&runner, "25");
    assert!(!extrusion_xy(&level.native, "Support").is_empty());
    assert!(extrusion_xy(&tilted.native, "Support").is_empty());
    assert!(extrusion_xy(&tilted.native, "Support interface").is_empty());
    tilted.compare(metadata());
}

fn native(runner: &OrcaRunner, y_tilt: &str) -> NativeCase {
    let input = rewrite_archive(CANTILEVER, |member, text| {
        (member == "Metadata/project_settings.config").then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["enable_support"] = json!("1");
            settings["support_type"] = json!("normal(auto)");
            settings["support_style"] = json!("default");
            settings["build_plate_tilt_y"] = json!(y_tilt);
            settings.to_string()
        })
    });
    NativeCase::slice(runner, &input, &format!("normal-plate-y-tilt-{y_tilt}-"))
}

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0)
}
