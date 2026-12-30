use ares_core::{ObjectTableColumn, ObjectTablePasteInput, ObjectTableRowType, PlaterSession};
use serde_json::json;

use crate::common::*;

#[test]
fn part_edits_and_object_propagation_follow_the_hierarchy() {
    let mut session = PlaterSession::load(SEAM.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object_row = table
        .rows
        .iter()
        .find(|row| row.row_type == ObjectTableRowType::Object)
        .unwrap();
    let part_row = table
        .rows
        .iter()
        .find(|row| row.volume_id.is_some())
        .unwrap();
    let object = row_ref(object_row);
    let part = row_ref(part_row);
    assert!(
        apply_edit(&mut session, part, "wall_loops", Some(json!(5)))
            .unwrap()
            .changed
            > 0
    );
    assert_eq!(
        session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .get("wall_loops")
            .map(String::as_str),
        Some("5")
    );
    assert!(
        apply_edit(&mut session, part, "wall_loops", Some(json!(2)))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .contains_key("wall_loops")
    );
    assert!(
        apply_edit(&mut session, object, "wall_loops", Some(json!("6")))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        apply_edit(&mut session, part, "wall_loops", Some(json!("6")))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .contains_key("wall_loops")
    );
    assert!(
        apply_edit(&mut session, part, "wall_loops", Some(json!("7")))
            .unwrap()
            .changed
            > 0
    );
    assert_eq!(
        session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .get("wall_loops")
            .map(String::as_str),
        Some("7")
    );
    assert!(
        apply_edit(&mut session, object, "wall_loops", Some(json!("7")))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .contains_key("wall_loops")
    );

    let mut session = PlaterSession::load(TWO_FIL.to_vec()).unwrap();
    let filament_part = session.object_table(None).unwrap();
    let part = filament_part
        .rows
        .iter()
        .find(|row| row.volume_id.is_some())
        .unwrap();
    assert!(cell_edit(
        &mut session,
        row_ref(part),
        ObjectTableColumn::Filament,
        Some(json!(2))
    ));
    assert_eq!(
        session.project().objects()[0].volumes()[part.volume.unwrap()].filament(),
        Some(2)
    );
    assert!(cell_edit(
        &mut session,
        row_ref(part),
        ObjectTableColumn::Filament,
        Some(json!(1))
    ));
    assert_eq!(
        session.project().objects()[0].volumes()[part.volume.unwrap()].filament(),
        None
    );
}

#[test]
fn paste_warnings_and_multi_row_same_column_paste() {
    let mut session = PlaterSession::load(SEAM.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object_row = table
        .rows
        .iter()
        .find(|row| row.row_type == ObjectTableRowType::Object)
        .unwrap();
    let part_row = table
        .rows
        .iter()
        .find(|row| row.volume_id.is_some())
        .unwrap();
    let object = row_ref(object_row);
    let part = row_ref(part_row);
    let multi = paste_plan(
        &session,
        &ObjectTablePasteInput {
            rows: &[object],
            column: ObjectTableColumn::WallLoops,
            text: "5",
            source_rows: 2,
            source_cols: 1,
            source_column: Some(ObjectTableColumn::WallLoops),
        },
    )
    .unwrap();
    assert_eq!(
        multi.warning.as_deref(),
        Some("Copying multiple cells is not supported.")
    );
    let wrong = paste_plan(
        &session,
        &ObjectTablePasteInput {
            rows: &[object],
            column: ObjectTableColumn::WallLoops,
            text: "5",
            source_rows: 1,
            source_cols: 1,
            source_column: Some(ObjectTableColumn::LayerHeight),
        },
    )
    .unwrap();
    assert_eq!(
        wrong.warning.as_deref(),
        Some("One cell can only be copied to one or more cells in the same column.")
    );
    let plan = paste_plan(
        &session,
        &ObjectTablePasteInput {
            rows: &[object, part],
            column: ObjectTableColumn::WallLoops,
            text: "5",
            source_rows: 1,
            source_cols: 1,
            source_column: Some(ObjectTableColumn::WallLoops),
        },
    )
    .unwrap();
    assert_eq!(plan.warning, None);
    assert_eq!(plan.cells.len(), 2);
    for cell in &plan.cells {
        assert!(
            apply_edit(
                &mut session,
                cell.row,
                "wall_loops",
                Some(cell.value.clone())
            )
            .unwrap()
            .changed
                > 0
        );
    }
    assert_eq!(
        session
            .project()
            .object_options(object_row.object)
            .get("wall_loops")
            .map(String::as_str),
        Some("5")
    );
    assert!(
        !session
            .project()
            .volume_options(object_row.object, part_row.volume.unwrap())
            .contains_key("wall_loops")
    );
    let wrong_part = paste_plan(
        &session,
        &ObjectTablePasteInput {
            rows: &[part],
            column: ObjectTableColumn::LayerHeight,
            text: "0.15",
            source_rows: 1,
            source_cols: 1,
            source_column: Some(ObjectTableColumn::LayerHeight),
        },
    )
    .unwrap();
    assert!(wrong_part.cells.is_empty());
}

#[test]
fn part_override_equal_to_the_changed_object_is_erased() {
    let mut session = PlaterSession::load(SEAM.to_vec()).unwrap();
    let table = session.object_table(None).unwrap();
    let object = row_ref(
        table
            .rows
            .iter()
            .find(|row| row.row_type == ObjectTableRowType::Object)
            .unwrap(),
    );
    let part2 = row_ref(
        table
            .rows
            .iter()
            .find(|row| row.volume_id == Some(2))
            .unwrap(),
    );
    assert!(
        apply_edit(&mut session, object, "wall_loops", Some(json!(4)))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        apply_edit(&mut session, part2, "wall_loops", Some(json!(4)))
            .unwrap()
            .changed
            > 0
    );
    assert!(
        !session
            .project()
            .volume_options(part2.object, part2.volume.unwrap())
            .contains_key("wall_loops")
    );
}
