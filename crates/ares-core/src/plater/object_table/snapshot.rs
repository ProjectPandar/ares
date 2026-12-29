use std::cmp::Ordering;

use crate::options::object_table::ObjectTableColumn;
use crate::{PlaterSession, SliceError};

mod cell;
mod side_panel;

use cell::{RowInput, build_row};

use super::values::{
    ObjectTableSort, ObjectTableSortColumn, ObjectTableValue, filament_choices, global_tokens,
};
use super::{ObjectTableColumnDef, ObjectTableRow};

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableSnapshot {
    pub extruder_count: usize,
    pub columns: Vec<ObjectTableColumnDef>,
    pub rows: Vec<ObjectTableRow>,
    pub filament_choices: Vec<String>,
}

struct Group {
    object: ObjectTableRow,
    parts: Vec<ObjectTableRow>,
    plate_text: String,
    name: String,
    filament: i32,
}

pub(super) fn snapshot(
    session: &PlaterSession,
    sort: ObjectTableSort,
) -> Result<ObjectTableSnapshot, SliceError> {
    let project = session.project();
    let global = global_tokens(project)?;
    let choices = filament_choices(&session.filament_slots().slots);
    let columns: Vec<ObjectTableColumnDef> = ObjectTableColumn::ALL
        .iter()
        .map(|&column| ObjectTableColumnDef::from_column(column))
        .collect();
    let mut groups = Vec::new();
    for (object_index, object) in project.objects().iter().enumerate() {
        let plate = session
            .plates
            .plates
            .iter()
            .position(|plate| plate.instances.contains(&(object_index, 0)))
            .map(|index| index as u32 + 1);
        let plate_text = plate.map_or_else(|| "Outside".to_owned(), |index| index.to_string());
        let object_row = build_row(RowInput {
            project,
            global: &global,
            choices: &choices,
            object_index,
            volume_index: None,
            plate,
            plate_text: &plate_text,
        })?;
        let mut parts = Vec::new();
        if object.volumes().len() > 1 {
            for (volume_index, _volume) in object.volumes().iter().enumerate() {
                parts.push(build_row(RowInput {
                    project,
                    global: &global,
                    choices: &choices,
                    object_index,
                    volume_index: Some(volume_index),
                    plate,
                    plate_text: &plate_text,
                })?);
            }
        }
        let name = object.name().to_owned();
        let filament = object_row_filament(&object_row);
        groups.push(Group {
            object: object_row,
            parts,
            plate_text,
            name,
            filament,
        });
    }
    sort_groups(&mut groups, sort);
    let mut rows = Vec::new();
    for group in groups {
        rows.push(group.object);
        rows.extend(group.parts);
    }
    Ok(ObjectTableSnapshot {
        extruder_count: project
            .settings()
            .project
            .print
            .nozzle_diameter
            .0
            .len()
            .max(1),
        columns,
        rows,
        filament_choices: choices,
    })
}

fn object_row_filament(row: &ObjectTableRow) -> i32 {
    row.cells
        .get(ObjectTableColumn::Filament.index())
        .and_then(|cell| cell.value.as_ref())
        .and_then(|value| match value {
            ObjectTableValue::Int(slot) => Some(*slot as i32),
            _ => None,
        })
        .unwrap_or(1)
}

fn sort_groups(groups: &mut [Group], sort: ObjectTableSort) {
    if sort.column == ObjectTableSortColumn::Default {
        groups.sort_by(|a, b| compare_plate(a, b, false));
        return;
    }
    groups.sort_by(|a, b| match sort.column {
        ObjectTableSortColumn::Name => compare_name(a, b, sort.descending),
        ObjectTableSortColumn::Filament => compare_filament(a, b, sort.descending),
        ObjectTableSortColumn::Plate => compare_plate(a, b, sort.descending),
        ObjectTableSortColumn::Default => Ordering::Equal,
    });
}

fn compare_name(a: &Group, b: &Group, descending: bool) -> Ordering {
    let order = a.name.cmp(&b.name);
    if descending { order.reverse() } else { order }
}

fn compare_filament(a: &Group, b: &Group, descending: bool) -> Ordering {
    let order = a.filament.to_string().cmp(&b.filament.to_string());
    if descending { order.reverse() } else { order }
}

fn compare_plate(a: &Group, b: &Group, descending: bool) -> Ordering {
    let plate = |group: &Group| -> i32 {
        if group.plate_text == "Outside" {
            100
        } else {
            group.plate_text.parse::<i32>().unwrap_or(0)
        }
    };
    let (pa, pb) = (plate(a), plate(b));
    if !descending {
        if pa < pb {
            Ordering::Less
        } else if a.plate_text == b.plate_text {
            a.name.cmp(&b.name)
        } else {
            Ordering::Equal
        }
    } else if pb < pa {
        Ordering::Less
    } else if pa == pb {
        b.name.cmp(&a.name)
    } else {
        Ordering::Equal
    }
}

pub(crate) use side_panel::side_panel;
