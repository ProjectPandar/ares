use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const FLOATING_INDEP0: &[u8] =
    include_bytes!("../../../../../tests/parity/support-continuity/floating-indep0.3mf");

#[test]
fn extra_perimeters_on_overhangs_nested_loops_match_native() {
    let project = rewrite_config(FLOATING_INDEP0, |config| {
        config["extra_perimeters_on_overhangs"] = json!("1");
    });
    compare_slice(&project, "sweep-extra-perimeters-overhangs-");
}
