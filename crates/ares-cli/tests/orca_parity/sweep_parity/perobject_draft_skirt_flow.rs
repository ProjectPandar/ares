use super::witness::rewrite_config;
use super::{compare_refusal, temp_root};
use crate::runner::OrcaRunner;
use serde_json::json;
use std::fs;

const CURVE_DEFAULT: &[u8] =
    include_bytes!("../../../../../tests/parity/mixed-filament-runtime/curve-default.3mf");

#[test]
fn per_object_draft_shield_skirt_flow_refusal_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-perobject-draft-flow-");
    let project = rewrite_config(CURVE_DEFAULT, |config| {
        config["draft_shield"] = json!("enabled");
        config["skirt_loops"] = json!("2");
        config["skirt_type"] = json!("perobject");
    });
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_refusal(&runner, &root, &argv, 156);
}
