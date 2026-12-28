use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const EXCLUDE_OUTLINE_IDENTITY: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/exclude-outline-identity.3mf");

#[test]
fn archimedean_top_surface_gap_fill_filament_matches_native() {
    let project = rewrite_config(EXCLUDE_OUTLINE_IDENTITY, |config| {
        config["top_surface_pattern"] = json!("archimedeanchords");
    });
    compare_slice(&project, "sweep-archimedean-top-surface-");
}
