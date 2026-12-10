use serde_json::json;

use super::vendor_preset_fixture::{compare_process, write_json};

const ROW_NAME: &str = "Manifest Height Template";
const SUB_PATH: &str = "process/include-height.json";

#[test]
fn omitted_name_and_instantiation_use_manifest_row() {
    compare("omitted", None, true);
}

#[test]
fn empty_name_and_instantiation_use_manifest_row() {
    compare("empty", Some(("", "")), true);
}

#[test]
fn named_vendor_include_control() {
    compare("named", Some((ROW_NAME, "false")), true);
}

#[test]
fn named_template_without_include_control() {
    compare("no-include", Some((ROW_NAME, "false")), false);
}

fn compare(label: &str, metadata: Option<(&str, &str)>, include: bool) {
    compare_process(
        &format!("vendor-nameless-include-{label}"),
        if include { "0.21" } else { "0.2" },
        |vendor, process| {
            let mut template = json!({
                "type": "process", "from": "system", "version": "2.5.0",
                "layer_height": "0.21",
            });
            if let Some((name, instantiation)) = metadata {
                template["name"] = json!(name);
                template["instantiation"] = json!(instantiation);
            }
            write_json(&vendor.join(SUB_PATH), &template);
            if include {
                process.insert("include".into(), json!([ROW_NAME]));
            }
            vec![json!({"name": ROW_NAME, "sub_path": SUB_PATH})]
        },
    );
}
