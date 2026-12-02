use super::{
    OrcaRunner, anchoring_zaa::sparse_infill_options::extrusion_xy, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};

const CANTILEVER: &[u8] =
    include_bytes!("../../../../../tests/parity/organic-support-first-layer/k1-no-raft.3mf");

#[test]
fn organic_support_on_a_level_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    assert!(!extrusion_xy(&level.native, "Support").is_empty());
    level.compare(metadata());
}

#[test]
fn plate_y_tilt_moves_organic_support_paths() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    let tilted = native(&runner, "25");
    let level_support = extrusion_xy(&level.native, "Support");
    let tilted_support = extrusion_xy(&tilted.native, "Support");
    assert!(!level_support.is_empty() && !tilted_support.is_empty());
    assert!(
        level_support != tilted_support,
        "plate Y tilt must move Native organic support extrusions"
    );
    tilted.compare(metadata());
}

fn native(runner: &OrcaRunner, y_tilt: &str) -> NativeCase {
    let input = rewrite_archive(CANTILEVER, |member, text| {
        (member == "Metadata/project_settings.config").then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["build_plate_tilt_y"] = json!(y_tilt);
            settings.to_string()
        })
    });
    NativeCase::slice(runner, &input, &format!("organic-plate-y-tilt-{y_tilt}-"))
}

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0)
}
