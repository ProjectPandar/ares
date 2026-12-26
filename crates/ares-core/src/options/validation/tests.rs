use std::collections::BTreeMap;

use serde_json::json;

use crate::project::raw_settings::RawConfigValue;

use super::cli_slice_options;

#[test]
fn cli_slice_options_preserves_single_element_costrings_containing_semicolon() {
    let raw = BTreeMap::from([(
        "extruder_bed_exclude_volumes".to_owned(),
        RawConfigValue::Text("0..25;10x10,20x10,20x20,10x20".to_owned()),
    )]);
    let options = cli_slice_options(&raw);
    assert_eq!(
        options.values.get("extruder_bed_exclude_volumes"),
        Some(&json!(["0..25;10x10,20x10,20x20,10x20"]))
    );
}

#[test]
fn cli_slice_options_preserves_multi_element_costrings_containing_semicolon() {
    let raw = BTreeMap::from([(
        "extruder_bed_exclude_volumes".to_owned(),
        RawConfigValue::List(vec![
            RawConfigValue::Text("0..25;10x10,20x10,20x20,10x20".to_owned()),
            RawConfigValue::Text(String::new()),
        ]),
    )]);
    let options = cli_slice_options(&raw);
    assert_eq!(
        options.values.get("extruder_bed_exclude_volumes"),
        Some(&json!(["0..25;10x10,20x10,20x20,10x20", ""]))
    );
}

#[test]
fn cli_slice_options_preserves_raw_scalar_costring_without_double_unescape() {
    let raw = BTreeMap::from([(
        "bed_exclude_volumes".to_owned(),
        RawConfigValue::Text(r#"0..25;10x10,20x10,20x20,10x20\n"raw" \path"#.to_owned()),
    )]);
    let options = cli_slice_options(&raw);
    assert_eq!(
        options.values.get("bed_exclude_volumes"),
        Some(&json!(r#"0..25;10x10,20x10,20x20,10x20\n"raw" \path"#))
    );
}

#[test]
fn cli_slice_options_preserves_points_groups_with_hash_delimiter() {
    let raw = BTreeMap::from([(
        "extruder_printable_area".to_owned(),
        RawConfigValue::List(vec![
            RawConfigValue::Text("0x0,100x0,100x100,0x100".to_owned()),
            RawConfigValue::Text("10x10,90x10,90x90,10x90".to_owned()),
        ]),
    )]);
    let options = cli_slice_options(&raw);
    assert_eq!(
        options.values.get("extruder_printable_area"),
        Some(&json!([
            [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
            [[10.0, 10.0], [90.0, 10.0], [90.0, 90.0], [10.0, 90.0]]
        ]))
    );
}
