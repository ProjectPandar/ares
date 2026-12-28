use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const BEAM0_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/medial-endpoint-zero/beam0-control.3mf");

#[test]
fn per_object_draft_shield_skirt_travel_matches_native() {
    let project = rewrite_config(BEAM0_CONTROL, |config| {
        config["draft_shield"] = json!("enabled");
        config["skirt_loops"] = json!("2");
        config["skirt_type"] = json!("perobject");
    });
    compare_slice(&project, "sweep-perobject-draft-skirt-travel-");
}
