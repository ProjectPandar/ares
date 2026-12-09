//! Keep the explicit leaf on the manifest route while varying a vendor-only parent key.

use std::fs;

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, read_json, stage_height_template, write_json};

const PARENT: &str = "ares_guarded_inherits_height";
const OTHER_PARENT: &str = "ares_guarded_inherits_alternate_height";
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

#[test]
fn colliding_vendor_inherits_matches_native() {
    compare_parents("collision", Some("InHeRiTs"), true, "0.21");
}

#[test]
fn alternate_vendor_inherits_control_matches_native() {
    compare_parents("alternate", None, true, "0.22");
}

fn compare_case(label: &str, inherits_key: Option<&str>, expected_height: &str) {
    compare_parents(label, inherits_key, false, expected_height);
}

fn compare_parents(
    label: &str,
    inherits_key: Option<&str>,
    use_alternate: bool,
    expected_height: &str,
) {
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
            if use_alternate {
                fields.insert("inherits".to_owned(), json!(OTHER_PARENT));
            }
            let path = format!("process/{MIDDLE}.json");
            if let Some(key) = inherits_key {
                let mut input = serde_json::to_string(&middle).unwrap();
                assert_eq!(input.pop(), Some('}'));
                fs::write(
                    vendor.join(&path),
                    format!("{input},{}:{}}}", json!(key), json!(PARENT)),
                )
                .unwrap();
            } else {
                write_json(&vendor.join(&path), &middle);
            }
            leaf.insert("inherits".to_owned(), json!(MIDDLE));

            let other = stage_height_template(vendor, OTHER_PARENT);
            let other_path = vendor.join(other["sub_path"].as_str().unwrap());
            let mut other_doc = read_json(&other_path);
            other_doc["layer_height"] = json!("0.22");
            write_json(&other_path, &other_doc);
            vec![
                stage_height_template(vendor, PARENT),
                other,
                json!({"name": MIDDLE, "sub_path": path}),
            ]
        },
    );
}
