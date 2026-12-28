use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const SCALED_DUPLICATE: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-affine-instances/scaled-duplicate.3mf");

#[test]
fn hilbertcurve_scaled_instance_bounds_match_native() {
    let project = rewrite_config(SCALED_DUPLICATE, |config| {
        config["sparse_infill_pattern"] = json!("hilbertcurve");
    });
    compare_slice(&project, "sweep-hilbert-scaled-bounds-");
}
