use serde_json::{Value, json};

const STOCK_SINGLE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");

#[test]
fn slices_a_duplicate_gcode_remap_axis_on_stock_ir3_v2() {
    super::compare_project("duplicate-gcode-remap-axis", duplicate_remap_axis());
}

fn duplicate_remap_axis() -> Vec<u8> {
    super::rewrite_project(STOCK_SINGLE, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.insert("gcode_remap_y".to_owned(), json!("rev_x"));
        serde_json::to_vec(&config).unwrap()
    })
}
