use ares_core::{
    ConfigOverrides, PresetRef, SyncColumn, SyncColumns, preset_sync_variant_apply,
    preset_sync_variant_rows,
};

fn catalog(outer: &str) -> String {
    format!(
        r#"{{"vendors":[],"imports":[{{"profiles":[{{"type":"process","name":"P","print_settings_id":"P","version":"2.5.5.0","from":"User","print_extruder_variant":["T1 SF","T2 SF","T3 SF"],"print_extruder_id":[1,2,3],"outer_wall_speed":{outer}}}]}}]}}"#
    )
}

fn columns(source: usize) -> SyncColumns {
    SyncColumns {
        columns: vec![
            SyncColumn {
                title: "T1 SF".into(),
                name: "T1 SF".into(),
                slot: 0,
            },
            SyncColumn {
                title: "T2 SF".into(),
                name: "T2 SF".into(),
                slot: 1,
            },
            SyncColumn {
                title: "T3 SF".into(),
                name: "T3 SF".into(),
                slot: 2,
            },
        ],
        source,
        toolheads: false,
    }
}

fn ref_p() -> PresetRef<'static> {
    PresetRef {
        kind: "process",
        name: "P",
    }
}

#[test]
fn both_columns_dirty_gives_one_row() {
    let input = catalog(r#"["200","200","200"]"#);
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["150","200","150"]}"#).unwrap();
    let rows =
        preset_sync_variant_rows(&input, ref_p(), &edits, &["outer_wall_speed"], &columns(0))
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].values,
        vec![Some("150".into()), Some("200".into()), Some("150".into())]
    );
}

#[test]
fn only_the_target_dirty_gives_no_row() {
    let input = catalog(r#"["200","200","200"]"#);
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["200","150","200"]}"#).unwrap();
    let rows =
        preset_sync_variant_rows(&input, ref_p(), &edits, &["outer_wall_speed"], &columns(0))
            .unwrap();
    assert!(rows.is_empty());
}

#[test]
fn short_vector_uses_first_value_and_apply_writes_two_values() {
    let input = catalog(r#"["200"]"#);
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["150"]}"#).unwrap();
    let two = SyncColumns {
        columns: vec![
            SyncColumn {
                title: "T1 SF".into(),
                name: "T1 SF".into(),
                slot: 0,
            },
            SyncColumn {
                title: "T2 SF".into(),
                name: "T2 SF".into(),
                slot: 1,
            },
        ],
        source: 0,
        toolheads: false,
    };
    let rows =
        preset_sync_variant_rows(&input, ref_p(), &edits, &["outer_wall_speed"], &two).unwrap();
    assert!(rows.is_empty());
    let applied = preset_sync_variant_apply(
        &input,
        ref_p(),
        &edits,
        &two,
        &[("outer_wall_speed".into(), 1)],
    )
    .unwrap();
    let value = serde_json::to_value(&applied).unwrap();
    assert_eq!(value["outer_wall_speed"], serde_json::json!(["150", "150"]));
}

#[test]
fn three_columns_apply_leaves_the_third_alone() {
    let input = catalog(r#"["200","200","250"]"#);
    let edits = ConfigOverrides::from_json(br#"{"outer_wall_speed":["150","200","250"]}"#).unwrap();
    let rows =
        preset_sync_variant_rows(&input, ref_p(), &edits, &["outer_wall_speed"], &columns(0))
            .unwrap();
    assert_eq!(
        rows[0].values,
        vec![Some("150".into()), Some("200".into()), Some("250".into())]
    );
    let applied = preset_sync_variant_apply(
        &input,
        ref_p(),
        &edits,
        &columns(0),
        &[("outer_wall_speed".into(), 1)],
    )
    .unwrap();
    let value = serde_json::to_value(&applied).unwrap();
    assert_eq!(
        value["outer_wall_speed"],
        serde_json::json!(["150", "150", "250"])
    );
}

#[test]
fn hybrid_tag_chooses_the_right_extruder_and_high_flow_targets() {
    let input = r#"{"modelId":"","bbl":true,"extruderCount":2,"extruderType":["Direct Drive","Direct Drive"],"extruderVariantList":["Direct Drive Standard,Direct Drive High Flow","Direct Drive Standard,Direct Drive High Flow"],"nozzleVolumeType":["High Flow","Hybrid"],"printExtruderId":[1,1,2,2],"printExtruderVariant":["Direct Drive Standard","Direct Drive High Flow","Direct Drive Standard","Direct Drive High Flow"]}"#;
    let columns = ares_core::process_extruder_sync_columns(input, 2).unwrap();
    assert_eq!(
        columns
            .columns
            .iter()
            .map(|column| column.title.as_str())
            .collect::<Vec<_>>(),
        vec!["Left HF", "Right HF"]
    );
    assert_eq!(
        columns
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        vec!["left nozzle", "right nozzle"]
    );
    assert_eq!(columns.source, 1);
    assert!(columns.toolheads);
    let no_slot = input.replace(
        r#""printExtruderId":[1,1,2,2]"#,
        r#""printExtruderId":[1,1]"#,
    );
    let columns = ares_core::process_extruder_sync_columns(&no_slot, 2).unwrap();
    assert!(columns.columns.is_empty());
}
