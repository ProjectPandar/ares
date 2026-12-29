use super::CatalogJson;

#[test]
fn replacing_or_deleting_a_preset_preserves_its_bundle_siblings() {
    let mut json = CatalogJson::new();
    json.push_import(
        r#"{"profiles":[{"type":"filament","name":"A"},{"type":"filament","name":"B"},{"type":"filament","name":"C"}]}"#,
    );
    json.replace_profile(
        "filament",
        "B",
        Some(r#"{"profiles":[{"type":"filament","name":"B","filament_density":["1.3"]}]}"#),
    );
    let value: serde_json::Value = serde_json::from_str(json.as_str()).unwrap();
    let names = |value: &serde_json::Value| -> Vec<String> {
        value["imports"][0]["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|profile| profile["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&value), ["A", "B", "C"]);
    assert_eq!(
        value["imports"][0]["profiles"][1]["filament_density"],
        serde_json::json!(["1.3"])
    );
    json.replace_profile("filament", "C", None);
    let value: serde_json::Value = serde_json::from_str(json.as_str()).unwrap();
    assert_eq!(names(&value), ["A", "B"]);
    json.replace_profile("filament", "A", None);
    json.replace_profile("filament", "B", None);
    let value: serde_json::Value = serde_json::from_str(json.as_str()).unwrap();
    assert_eq!(value["imports"], serde_json::json!([]));
}
