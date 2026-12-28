use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const OUTER_GRID: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-auto-brim-support/outer-grid.3mf");

#[test]
fn per_object_draft_shield_skirt_layers_match_native() {
    let project = rewrite_config(OUTER_GRID, |config| {
        config["draft_shield"] = json!("enabled");
        config["skirt_loops"] = json!("2");
        config["skirt_type"] = json!("perobject");
    });
    compare_slice(&project, "sweep-perobject-draft-skirt-");
}
