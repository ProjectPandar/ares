use ares_core::{
    ObjectTableColumn, ObjectTableRowType, ObjectTableSort, ObjectTableSortColumn, PlaterSession,
    all_visible_options, object_table_key, part_table_key, visible_options,
};
use serde_json::json;

use crate::common::*;

#[test]
fn rows_columns_sorting_and_side_panel_follow_the_table_model() {
    let session = PlaterSession::load(SEAM.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    assert_eq!(table.columns.len(), 16);
    for (column, decimals) in [
        (ObjectTableColumn::OuterWallSpeed, 0),
        (ObjectTableColumn::SparseInfillDensity, 1),
        (ObjectTableColumn::LayerHeight, 2),
    ] {
        let value = serde_json::to_value(&table.columns[column.index()]).unwrap();
        assert_eq!(value["decimals"], serde_json::json!(decimals));
    }
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.rows[0].row_type, ObjectTableRowType::Object);
    assert!(
        table.rows[1..]
            .iter()
            .all(|row| row.row_type == ObjectTableRowType::Volume)
    );
    assert!(
        table.rows[1].cells[ObjectTableColumn::Printable.index()]
            .value
            .is_none()
    );
    assert!(
        table.rows[1].cells[ObjectTableColumn::LayerHeight.index()]
            .text
            .is_empty()
    );
    assert!(table.rows[1].cells[ObjectTableColumn::WallLoops.index()].editable);
    let name_sorted = session
        .object_table(Some(ObjectTableSort {
            column: ObjectTableSortColumn::Name,
            descending: true,
        }))
        .unwrap();
    assert_eq!(name_sorted.rows[0].object_id, table.rows[0].object_id);
    assert!(
        name_sorted.rows[1..]
            .iter()
            .all(|row| row.row_type == ObjectTableRowType::Volume)
    );

    let mut session = PlaterSession::load(X1C.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    assert!(
        apply_edit(
            &mut session,
            row_ref(&table.rows[0]),
            "wall_loops",
            Some(json!(5))
        )
        .unwrap()
        .changed
            > 0
    );
    let panel = session
        .object_table_side_panel(row_ref(&table.rows[0]), "All")
        .unwrap();
    assert_eq!(panel.categories.len(), 1);
    assert_eq!(panel.categories[0].name, "Strength");
    assert!(
        panel.categories[0]
            .options
            .iter()
            .any(|option| option.key == "wall_loops" && option.modified)
    );
    let quality = session
        .object_table_side_panel(row_ref(&table.rows[0]), "Quality")
        .unwrap();
    assert_eq!(quality.categories[0].name, "Quality");
    assert!(
        quality.categories[0]
            .options
            .iter()
            .any(|option| option.key == "layer_height")
    );
}

#[test]
fn settings_factory_category_keys_belong_to_the_table_tabs() {
    let mut failures = Vec::new();
    for (_, options) in all_visible_options(false) {
        for option in options {
            if !object_table_key(option.key) {
                failures.push(format!("object {}", option.key));
            }
        }
    }
    for category in ["Quality", "Support", "Speed"] {
        for option in visible_options(category, false) {
            if !object_table_key(option.key) {
                failures.push(format!("object {}", option.key));
            }
        }
    }
    for (_, options) in all_visible_options(true) {
        for option in options {
            if !part_table_key(option.key) {
                failures.push(format!("part {}", option.key));
            }
        }
    }
    for category in ["Quality", "Strength", "Speed"] {
        for option in visible_options(category, true) {
            if !part_table_key(option.key) {
                failures.push(format!("part {}", option.key));
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "unaccepted category keys: {failures:?}"
    );
}

#[test]
fn name_and_plate_sorting_toggle_object_rows_and_keep_parts_grouped() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let objects: Vec<_> = table
        .rows
        .iter()
        .filter(|row| row.row_type == ObjectTableRowType::Object)
        .collect();
    assert_eq!(objects.len(), 2);
    assert!(cell_edit(
        &mut session,
        row_ref(objects[0]),
        ObjectTableColumn::Name,
        Some(json!("Z"))
    ));
    assert!(cell_edit(
        &mut session,
        row_ref(objects[1]),
        ObjectTableColumn::Name,
        Some(json!("A"))
    ));
    let ascending = session
        .object_table(Some(ObjectTableSort {
            column: ObjectTableSortColumn::Name,
            descending: false,
        }))
        .unwrap();
    assert_eq!(
        ascending.rows[0].cells[ObjectTableColumn::Name.index()].text,
        "A"
    );
    assert_eq!(ascending.rows[1].object_id, objects[0].object_id);
    let descending = session
        .object_table(Some(ObjectTableSort {
            column: ObjectTableSortColumn::Name,
            descending: true,
        }))
        .unwrap();
    assert_eq!(
        descending.rows[0].cells[ObjectTableColumn::Name.index()].text,
        "Z"
    );
    assert_eq!(descending.rows[0].object_id, objects[0].object_id);
    let plate = session
        .object_table(Some(ObjectTableSort {
            column: ObjectTableSortColumn::Plate,
            descending: true,
        }))
        .unwrap();
    assert_eq!(plate.rows[0].object_id, objects[0].object_id);
}
