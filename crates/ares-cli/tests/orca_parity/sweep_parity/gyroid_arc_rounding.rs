use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const WALL_GENERATOR_ARACHNE: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);

#[test]
fn combined_gyroid_arc_centres_match_native_rounding() {
    let project = rewrite_config(WALL_GENERATOR_ARACHNE, |config| {
        config["sparse_infill_pattern"] = json!("gyroid");
        config["infill_combination"] = json!("1");
    });
    compare_slice(&project, "sweep-gyroid-arc-rounding-");
}
