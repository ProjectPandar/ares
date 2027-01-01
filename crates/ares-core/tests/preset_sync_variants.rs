use ares_core::{ConfigOverrides, PresetRef, preset_sync_variant_apply, preset_sync_variant_rows};

fn catalog() -> String {
    r#"{"vendors":[],"imports":[{"profiles":[{"type":"process","name":"P","print_settings_id":"P","version":"2.5.5.0","from":"User","print_extruder_variant":["Left SF","Right SF"],"print_extruder_id":[1,2],"outer_wall_speed":["200","200"]}]}]}"#.to_owned()
}

#[test]
fn sync_variant_rows_and_apply_copy_the_checked_slices() {
    let input = catalog();
    let source = PresetRef {
        kind: "process",
        name: "P",
    };
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["150","200"]}"#).unwrap();
    let rows = preset_sync_variant_rows(&input, source, &edits, 0, &[1]).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].option, "outer_wall_speed");
    assert_eq!(rows[0].label_path, "outer_wall_speed");
    assert_eq!(rows[0].source, "150");
    assert_eq!(rows[0].target_variant, 1);
    assert_eq!(rows[0].target, "200");
    let applied = preset_sync_variant_apply(
        &input,
        source,
        &edits,
        0,
        &[("outer_wall_speed".to_owned(), 1)],
    )
    .unwrap();
    let value = serde_json::to_value(&applied).unwrap();
    assert_eq!(value["outer_wall_speed"], serde_json::json!(["150", "150"]));
}
