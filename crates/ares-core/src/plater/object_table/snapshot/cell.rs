use std::collections::BTreeMap;

use crate::options::object_table::ObjectTableColumn;
use crate::{Project, ProjectObject, ProjectVolume, ProjectVolumeType, SliceError};

use super::super::values::{
    ObjectTableRowType, ObjectTableValue, decode_token, filament_text, format_token,
};
use super::super::{ObjectTableCell, ObjectTableRow};

pub(super) fn build_row(
    project: &Project,
    global: &BTreeMap<String, String>,
    choices: &[String],
    object_index: usize,
    volume_index: Option<usize>,
    plate: Option<u32>,
    plate_text: &str,
) -> Result<ObjectTableRow, SliceError> {
    let object = &project.objects()[object_index];
    let volume = volume_index.map(|index| &object.volumes()[index]);
    let is_part = volume.is_some();
    let object_options = project.table_object_options(object_index);
    let volume_options = volume_index.map_or_else(BTreeMap::new, |index| {
        project.table_volume_options(object_index, index)
    });
    let object_filament = object.filament().filter(|&slot| slot != 0).unwrap_or(1);
    let mut cells = Vec::with_capacity(ObjectTableColumn::ALL.len());
    for &column in &ObjectTableColumn::ALL {
        cells.push(build_cell(CellInput {
            column,
            object,
            volume,
            is_part,
            global,
            object_options: &object_options,
            volume_options: &volume_options,
            choices,
            object_filament,
            plate_text,
        })?);
    }
    Ok(ObjectTableRow {
        object: object_index,
        volume: volume_index,
        object_id: object.id(),
        volume_id: volume.map(ProjectVolume::id),
        row_type: if is_part {
            ObjectTableRowType::Volume
        } else {
            ObjectTableRowType::Object
        },
        plate_index: plate,
        cells,
    })
}

struct CellInput<'a> {
    column: ObjectTableColumn,
    object: &'a ProjectObject,
    volume: Option<&'a ProjectVolume>,
    is_part: bool,
    global: &'a BTreeMap<String, String>,
    object_options: &'a BTreeMap<String, String>,
    volume_options: &'a BTreeMap<String, String>,
    choices: &'a [String],
    object_filament: i32,
    plate_text: &'a str,
}

fn build_cell(input: CellInput<'_>) -> Result<ObjectTableCell, SliceError> {
    let CellInput {
        column,
        object,
        volume,
        is_part,
        global,
        object_options,
        volume_options,
        choices,
        object_filament,
        plate_text,
    } = input;
    let empty = ObjectTableCell {
        text: String::new(),
        value: None,
        original: None,
        modified: false,
        editable: false,
        choices: None,
        choice_values: None,
    };
    if is_part && column.object_only() {
        return Ok(empty);
    }
    if column.icon() {
        let target = column.value_column();
        let (_, value, _original, modified) = config_values(
            target,
            column.config_key().unwrap_or(""),
            is_part,
            global,
            object_options,
            volume_options,
            choices,
        )?;
        return Ok(ObjectTableCell {
            modified: value.is_some() && modified,
            editable: false,
            ..empty
        });
    }
    match column {
        ObjectTableColumn::Printable => {
            let value = object
                .instances()
                .first()
                .is_none_or(|instance| instance.printable());
            Ok(ObjectTableCell {
                text: "-".to_owned(),
                value: Some(ObjectTableValue::Bool(value)),
                original: Some(ObjectTableValue::Bool(value)),
                modified: false,
                editable: true,
                choices: None,
                choice_values: None,
            })
        }
        ObjectTableColumn::PlateIndex => {
            let value = plate_text.to_owned();
            Ok(ObjectTableCell {
                text: value.clone(),
                value: Some(ObjectTableValue::String(value.clone())),
                original: Some(ObjectTableValue::String(value)),
                modified: false,
                editable: false,
                choices: None,
                choice_values: None,
            })
        }
        ObjectTableColumn::Name => {
            let name = volume.map_or_else(
                || object.name().to_owned(),
                |volume| volume.name().trim_start_matches(' ').to_owned(),
            );
            let text = if is_part {
                format!("  {name}")
            } else {
                name.clone()
            };
            Ok(ObjectTableCell {
                text: text.clone(),
                value: Some(ObjectTableValue::String(text.clone())),
                original: Some(ObjectTableValue::String(text)),
                modified: false,
                editable: true,
                choices: None,
                choice_values: None,
            })
        }
        ObjectTableColumn::Filament => {
            let (slot, original) = match volume {
                None => (object_filament, global_filament(global)),
                Some(volume) => {
                    let slot = volume
                        .filament()
                        .filter(|&slot| slot != 0 && slot != object_filament)
                        .unwrap_or(object_filament);
                    (slot, object_filament)
                }
            };
            let editable = volume.is_none_or(|volume| {
                matches!(
                    volume.volume_type(),
                    ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
                )
            });
            Ok(ObjectTableCell {
                text: filament_text(slot, choices),
                value: Some(ObjectTableValue::Int(i64::from(slot))),
                original: Some(ObjectTableValue::Int(i64::from(original))),
                modified: slot != original,
                editable,
                choices: Some(choices.to_vec()),
                choice_values: None,
            })
        }
        _ => {
            let key = column.config_key().expect("config column");
            let (text, value, original, modified) = config_values(
                column,
                key,
                is_part,
                global,
                object_options,
                volume_options,
                choices,
            )?;
            Ok(ObjectTableCell {
                text,
                value,
                original,
                modified,
                editable: column.editable(),
                choices: (column == ObjectTableColumn::BrimType).then(|| {
                    ObjectTableColumn::brim_choices()
                        .iter()
                        .map(|&label| label.to_owned())
                        .collect()
                }),
                choice_values: (column == ObjectTableColumn::BrimType).then(|| {
                    ObjectTableColumn::brim_values()
                        .iter()
                        .map(|&value| value.to_owned())
                        .collect()
                }),
            })
        }
    }
}

fn global_filament(global: &BTreeMap<String, String>) -> i32 {
    global
        .get("extruder")
        .and_then(|token| decode_token("extruder", token).ok())
        .and_then(|value| value.as_i64())
        .filter(|&slot| slot > 0)
        .map_or(1, |slot| slot as i32)
}

fn config_values(
    column: ObjectTableColumn,
    key: &str,
    is_part: bool,
    global: &BTreeMap<String, String>,
    object_options: &BTreeMap<String, String>,
    volume_options: &BTreeMap<String, String>,
    choices: &[String],
) -> Result<
    (
        String,
        Option<ObjectTableValue>,
        Option<ObjectTableValue>,
        bool,
    ),
    SliceError,
> {
    let default = || {
        crate::option_definition(key)
            .map(|definition| definition.default_wire_value.to_owned())
            .unwrap_or_default()
    };
    let global_token = global.get(key).cloned().unwrap_or_else(default);
    let object_token = object_options.get(key).cloned();
    let origin_token = if is_part {
        object_token.clone().unwrap_or_else(|| global_token.clone())
    } else {
        global_token
    };
    let target_token = if is_part {
        volume_options.get(key).cloned()
    } else {
        object_token
    };
    let effective_token = target_token.clone().unwrap_or_else(|| origin_token.clone());
    let (text, value) = format_token(column, &effective_token, choices)?;
    let (_, original) = format_token(column, &origin_token, choices)?;
    let modified = effective_token != origin_token;
    Ok((text, Some(value), Some(original), modified))
}
