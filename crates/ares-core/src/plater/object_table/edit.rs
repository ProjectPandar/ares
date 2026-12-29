use crate::options::object_table::ObjectTableColumn;
use crate::{PlaterSession, SliceError};

use super::ObjectTableOptionEdit;
use super::input::{encode_cell, encode_side_edit, global_for, parse_cell, validate_row};
use super::values::{ObjectTableRowRef, global_tokens};

mod reload;

use reload::reload_category;

pub(super) fn edit_cell(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: Option<serde_json::Value>,
) -> Result<bool, SliceError> {
    validate_row(session.project(), row)?;
    let Some(value) = value else {
        return Ok(false);
    };
    let Some(parsed) = parse_cell(session, row, column, &value)? else {
        return Ok(false);
    };
    match column {
        ObjectTableColumn::Printable => {
            let Some(printable) = parsed.as_bool() else {
                return Ok(false);
            };
            let Some(object) = session.project.objects().get(row.object) else {
                return Ok(false);
            };
            if object.instances().is_empty() {
                return Ok(false);
            }
            session
                .project
                .set_instance_printable(row.object, 0, printable);
            Ok(true)
        }
        ObjectTableColumn::Name => {
            let Some(text) = parsed.as_str() else {
                return Ok(false);
            };
            if let Some(volume) = row.volume {
                let name = text.trim_start_matches(' ').to_owned();
                let current = session.project.objects()[row.object].volumes()[volume]
                    .name()
                    .trim_start_matches(' ')
                    .to_owned();
                if current == name {
                    return Ok(false);
                }
                session.project.set_volume_name(row.object, volume, name)?;
                Ok(true)
            } else {
                if session.project.objects()[row.object].name() == text {
                    return Ok(false);
                }
                session.project.set_object_name(row.object, text.to_owned());
                Ok(true)
            }
        }
        ObjectTableColumn::Filament => apply_filament(session, row, &parsed),
        _ => {
            let global = global_tokens(session.project())?;
            let stored = encode_cell(session.project(), row, column, &global, &parsed)?;
            let key = column.config_key().expect("config column");
            session
                .project
                .set_table_option(row.object, row.volume, key, stored.as_deref())?;
            if column.category() != "All" {
                reload_category(&mut session.project, row, column.category(), &global)?;
            }
            Ok(true)
        }
    }
}

fn apply_filament(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    value: &serde_json::Value,
) -> Result<bool, SliceError> {
    let Some(slot) = value.as_i64().map(|slot| slot as i32) else {
        return Ok(false);
    };
    let object = row.object;
    let object_slot = session.project.objects()[object]
        .filament()
        .filter(|&value| value != 0)
        .unwrap_or(1);
    let changed = match row.volume {
        None => session.project.objects()[object].filament() != Some(slot),
        Some(volume) => {
            let desired = if slot == object_slot {
                None
            } else {
                Some(slot)
            };
            session.project.objects()[object].volumes()[volume].filament() != desired
        }
    };
    let mut edits = std::mem::take(&mut session.filament_edits);
    let result = session
        .project
        .set_table_filament(object, row.volume, slot, &mut edits);
    session.filament_edits = edits;
    result?;
    Ok(changed || row.volume.is_none())
}

pub(super) fn apply_edits(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    category: &str,
    edits: &[ObjectTableOptionEdit],
) -> Result<usize, SliceError> {
    validate_row(session.project(), row)?;
    let global = global_for(session.project())?;
    let mut changed = 0;
    for edit in edits {
        if edit.key == "extruder" {
            let Some(value) = &edit.value else {
                continue;
            };
            let Some(parsed) = parse_cell(session, row, ObjectTableColumn::Filament, value)? else {
                continue;
            };
            changed += usize::from(apply_filament(session, row, &parsed)?);
            continue;
        }
        let Some(value) = &edit.value else {
            session
                .project
                .set_table_option(row.object, row.volume, &edit.key, None)?;
            changed += 1;
            continue;
        };
        let Some(stored) = encode_edit(session, row, &edit.key, value, &global)? else {
            continue;
        };
        session
            .project
            .set_table_option(row.object, row.volume, &edit.key, stored.as_deref())?;
        changed += 1;
    }
    if category != "All" {
        reload_category(&mut session.project, row, category, &global)?;
    }
    Ok(changed)
}

fn encode_edit(
    session: &PlaterSession,
    row: ObjectTableRowRef,
    key: &str,
    value: &serde_json::Value,
    global: &std::collections::BTreeMap<String, String>,
) -> Result<Option<Option<String>>, SliceError> {
    if let Some(column) = ObjectTableColumn::ALL
        .into_iter()
        .find(|column| column.config_key() == Some(key))
    {
        let Some(parsed) = parse_cell(session, row, column, value)? else {
            return Ok(None);
        };
        return Ok(Some(encode_cell(
            session.project(),
            row,
            column,
            global,
            &parsed,
        )?));
    }
    Ok(Some(encode_side_edit(
        session.project(),
        row,
        key,
        global,
        value,
    )?))
}
