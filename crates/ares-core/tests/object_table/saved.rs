use ares_core::{ConfigOverrides, ObjectTableColumn, ObjectTableRowType, PlaterSession};
use serde_json::json;

use crate::common::*;

#[test]
fn opening_and_closing_the_table_keeps_the_saved_project_byte_identical() {
    let session = PlaterSession::load(X1C.to_vec()).unwrap();
    let before = session.save_project(&ConfigOverrides::default()).unwrap();
    let table = session.object_table(None).unwrap();
    assert!(!table.rows.is_empty());
    let _ = session
        .object_table_side_panel(row_ref(&table.rows[0]), "All")
        .unwrap();
    let after = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(before, after);
}

#[test]
fn saved_object_and_part_edits_match_the_original_window() {
    let mut session = PlaterSession::load(X1C.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object = row_ref(&table.rows[0]);
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::Printable, Some(json!(false)))
            .unwrap()
    );
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::WallLoops, Some(json!("5")))
            .unwrap()
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(saved_objects(&saved), saved_objects(PRINTABLE_WALL5));
    assert_eq!(saved_printable(&saved), saved_printable(PRINTABLE_WALL5));

    let mut session = PlaterSession::load(SEAM.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object_row = table
        .rows
        .iter()
        .find(|row| row.row_type == ObjectTableRowType::Object)
        .unwrap();
    assert!(
        session
            .object_table_edit_cell(
                row_ref(object_row),
                ObjectTableColumn::Printable,
                Some(json!(false))
            )
            .unwrap()
    );
    let part = table
        .rows
        .iter()
        .find(|row| row.volume_id.is_some())
        .unwrap();
    assert!(
        session
            .object_table_edit_cell(
                row_ref(part),
                ObjectTableColumn::WallLoops,
                Some(json!("5"))
            )
            .unwrap()
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(saved_objects(&saved), saved_objects(PART_WALL5));
    assert_eq!(saved_printable(&saved), saved_printable(PART_WALL5));
}

#[test]
fn edits_store_differences_refuse_invalid_numbers_and_reset_to_inherited() {
    let mut session = PlaterSession::load(X1C.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object = row_ref(&table.rows[0]);
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::WallLoops, Some(json!("5")))
            .unwrap()
    );
    assert_eq!(
        session
            .project()
            .object_options(0)
            .get("wall_loops")
            .map(String::as_str),
        Some("5")
    );
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::WallLoops, Some(json!("2")))
            .unwrap()
    );
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("wall_loops")
    );

    assert!(
        !session
            .object_table_edit_cell(object, ObjectTableColumn::LayerHeight, Some(json!("abc")))
            .unwrap()
    );
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("layer_height")
    );
    assert!(
        !session
            .object_table_edit_cell(
                object,
                ObjectTableColumn::SparseInfillDensity,
                Some(json!("120"))
            )
            .unwrap()
    );
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::LayerHeight, Some(json!("0.15")))
            .unwrap()
    );
    assert_eq!(
        session
            .project()
            .object_options(0)
            .get("layer_height")
            .map(String::as_str),
        Some("0.15")
    );
    assert!(
        session
            .object_table_reset(object, ObjectTableColumn::LayerHeightReset)
            .unwrap()
    );
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("layer_height")
    );
    assert!(
        !session
            .object_table_reset(object, ObjectTableColumn::LayerHeightReset)
            .unwrap()
    );

    let mut session = PlaterSession::load(TWO_FIL.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object = row_ref(&table.rows[0]);
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::Filament, Some(json!(1)))
            .unwrap()
    );
    assert_eq!(session.project().objects()[0].filament(), Some(1));
    assert!(
        session
            .object_table_edit_cell(object, ObjectTableColumn::Filament, Some(json!(2)))
            .unwrap()
    );
    assert_eq!(session.project().objects()[0].filament(), Some(2));
}
