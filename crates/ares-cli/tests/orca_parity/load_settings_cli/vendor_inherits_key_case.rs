//! Keep the explicit leaf on the manifest route while varying a vendor-only parent key.

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, read_json, stage_height_template, write_json};

const PARENT: &str = "ares_guarded_inherits_height";
const MIDDLE: &str = "ares_guarded_inherits_middle";

#[test]
fn mixed_case_vendor_inherits_matches_native() {
    compare_case("mixed-case", Some("InHeRiTs"), "0.21");
}

#[test]
fn lowercase_vendor_inherits_control_matches_native() {
    compare_case("lowercase", Some("inherits"), "0.21");
}

#[test]
fn absent_vendor_inherits_control_matches_native() {
    compare_case("absent", None, "0.2");
}

fn compare_case(label: &str, inherits_key: Option<&str>, expected_height: &str) {
    compare_process(
        &format!("vendor-inherits-{label}"),
        expected_height,
        |vendor, leaf| {
            assert_eq!(leaf["inherits"], "fdm_process_creality_common");
            let common = read_json(&vendor.join("process/fdm_process_creality_common.json"));
            assert_eq!(common["inherits"], "fdm_process_common");
            let mut middle = read_json(&vendor.join("process/fdm_process_common.json"));
            assert!(middle.get("inherits").is_none() && middle.get("include").is_none());
            assert!(common.get("include").is_none());

            let fields = middle.as_object_mut().unwrap();
            fields.extend(common.as_object().unwrap().clone());
            fields.insert("name".to_owned(), json!(MIDDLE));
            fields.insert("version".to_owned(), json!("2.5.0"));
            assert_eq!(fields["instantiation"], "false");
            assert!(!fields.contains_key("InHeRiTs"));
            fields.remove("inherits");
            fields.remove("layer_height");
            if let Some(key) = inherits_key {
                fields.insert(key.to_owned(), json!(PARENT));
            }
            let path = format!("process/{MIDDLE}.json");
            write_json(&vendor.join(&path), &middle);
            leaf.insert("inherits".to_owned(), json!(MIDDLE));

            vec![
                stage_height_template(vendor, PARENT),
                json!({"name": MIDDLE, "sub_path": path}),
            ]
        },
    );
}
