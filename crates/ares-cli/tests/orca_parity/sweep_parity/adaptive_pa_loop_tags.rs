use super::witness::{compare_slice, rewrite_config};
use serde_json::json;

const BELT_BRIM_ADAPTIVE_PA: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-brim-fallback/auto-brim-adaptive-pa.3mf");
const BRIM_EARS: &[u8] =
    include_bytes!("../../../../../tests/parity/per-object-skirt-brim-types/brim-ears.3mf");
const LATERAL_MULTILINE: &[u8] =
    include_bytes!("../../../../../tests/parity/lateral-multiline/ll-n2-1BOiIb.3mf");
const METADATA_AFTER_NAMED_MISSING: &[u8] = include_bytes!(
    "../../../../../tests/parity/3mf-import-attribute-defaults/metadata-after-named-missing.3mf"
);

fn enable_adaptive_pa(project: &[u8]) -> Vec<u8> {
    rewrite_config(project, |config| {
        config["gcode_comments"] = json!("1");
        config["enable_pressure_advance"] = json!(["1"]);
        config["adaptive_pressure_advance"] = json!(["1"]);
    })
}

#[test]
fn adaptive_pa_loop_tags_match_native() {
    let project = rewrite_config(BELT_BRIM_ADAPTIVE_PA, |config| {
        config["gcode_comments"] = json!("1");
    });
    compare_slice(&project, "sweep-adaptive-pa-loop-tags-");
}

#[test]
fn adaptive_pa_ordinary_loop_markers_match_native() {
    for (label, project) in [
        ("brim-ears", BRIM_EARS),
        ("lateral-multiline", LATERAL_MULTILINE),
        ("metadata-after-named-missing", METADATA_AFTER_NAMED_MISSING),
    ] {
        let project = enable_adaptive_pa(project);
        compare_slice(&project, &format!("sweep-adaptive-pa-ordinary-{label}-"));
    }
}
