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
    assert!(cell_edit(
        &mut session,
        object,
        ObjectTableColumn::Printable,
        Some(json!(false))
    ));
    assert!(
        apply_edit(&mut session, object, "wall_loops", Some(json!(5)))
            .unwrap()
            .changed
            > 0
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
    assert!(cell_edit(
        &mut session,
        row_ref(object_row),
        ObjectTableColumn::Printable,
        Some(json!(false))
    ));
    let part = table
        .rows
        .iter()
        .find(|row| row.volume_id.is_some())
        .unwrap();
    assert!(
        apply_edit(&mut session, row_ref(part), "wall_loops", Some(json!(5)))
            .unwrap()
            .changed
            > 0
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
        apply_edit(&mut session, object, "wall_loops", Some(json!(5)))
            .unwrap()
            .changed
            > 0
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
        apply_edit(&mut session, object, "wall_loops", Some(json!(2)))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("wall_loops")
    );

    let bad = apply_edit(&mut session, object, "layer_height", Some(json!("abc")));
    assert!(bad.is_err() || bad.unwrap().changed == 0);
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("layer_height")
    );
    let bad = apply_edit(
        &mut session,
        object,
        "sparse_infill_density",
        Some(json!(120)),
    );
    assert!(bad.is_err() || bad.unwrap().changed == 0);
    assert!(
        apply_edit(&mut session, object, "layer_height", Some(json!(0.15)))
            .unwrap()
            .changed
            > 0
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
        apply_edit(&mut session, object, "layer_height", None)
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .object_options(0)
            .contains_key("layer_height")
    );

    let mut session = PlaterSession::load(TWO_FIL.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object = row_ref(&table.rows[0]);
    assert!(cell_edit(
        &mut session,
        object,
        ObjectTableColumn::Filament,
        Some(json!(1))
    ));
    assert_eq!(session.project().objects()[0].filament(), Some(1));
    assert!(cell_edit(
        &mut session,
        object,
        ObjectTableColumn::Filament,
        Some(json!(2))
    ));
    assert_eq!(session.project().objects()[0].filament(), Some(2));
}

#[test]
fn outer_wall_speed_edits_keep_the_other_variants_and_compare_the_whole_list() {
    let mut session = PlaterSession::load(X1C.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object_row = table
        .rows
        .iter()
        .find(|row| row.row_type == ObjectTableRowType::Object)
        .unwrap();
    let object_id = object_row.object_id;
    let object = row_ref(object_row);
    assert!(
        apply_edit(&mut session, object, "outer_wall_speed", Some(json!(180)))
            .unwrap()
            .changed
            > 0
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(saved_objects(&saved), saved_objects(OUTER_WALL_OBJECT));
    apply_edit(&mut session, object, "outer_wall_speed", Some(json!(200))).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let objects = saved_objects(&saved);
    assert!(
        !objects[&object_id.to_string()]
            .0
            .contains_key("outer_wall_speed")
    );

    let mut session = PlaterSession::load(OUTER_WALL_PART.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let part = row_ref(
        table
            .rows
            .iter()
            .find(|row| row.volume_id.is_some())
            .unwrap(),
    );
    apply_edit(&mut session, part, "outer_wall_speed", None).unwrap();
    assert!(
        apply_edit(&mut session, part, "outer_wall_speed", Some(json!(180)))
            .unwrap()
            .changed
            > 0
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let objects = saved_objects(&saved);
    let saved_part = objects
        .values()
        .flat_map(|(_, parts)| parts.values())
        .find(|metadata| metadata.contains_key("outer_wall_speed"))
        .unwrap();
    assert_eq!(
        saved_part.get("outer_wall_speed").map(String::as_str),
        Some("180,350")
    );
    apply_edit(&mut session, part, "outer_wall_speed", Some(json!(200))).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let objects = saved_objects(&saved);
    let saved_part = objects
        .values()
        .flat_map(|(_, parts)| parts.values())
        .find(|metadata| metadata.contains_key("outer_wall_speed"));
    assert!(
        saved_part.is_none(),
        "outer_wall_speed override stayed: {saved_part:?}"
    );
}
