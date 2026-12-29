use std::collections::BTreeMap;

use crate::options::object_table::{CATEGORY_ALL, all_visible_options, visible_options};
use crate::{PlaterSession, SliceError};

use super::super::values::{ObjectTableRowRef, global_tokens};
use super::super::{ObjectTableSideCategory, ObjectTableSideOption, ObjectTableSidePanel};

pub(crate) fn side_panel(
    session: &PlaterSession,
    row: ObjectTableRowRef,
    category: &str,
) -> Result<ObjectTableSidePanel, SliceError> {
    let project = session.project();
    let object = project
        .objects()
        .get(row.object)
        .ok_or_else(|| SliceError::InvalidInput(format!("no object {}", row.object)))?;
    if let Some(volume) = row.volume
        && volume >= object.volumes().len()
    {
        return Err(SliceError::InvalidInput("no model volume".into()));
    }
    let is_part = row.volume.is_some();
    let global = global_tokens(project)?;
    let object_options = project.table_object_options(row.object);
    let volume_options = row.volume.map_or_else(BTreeMap::new, |volume| {
        project.table_volume_options(row.object, volume)
    });
    let mut inherited = global.clone();
    if is_part {
        inherited.extend(object_options.clone());
    }
    let overrides = if is_part {
        volume_options
    } else {
        object_options
    };
    let origin_token = |key: &str| -> String {
        inherited
            .get(key)
            .cloned()
            .or_else(|| {
                crate::option_definition(key)
                    .map(|definition| definition.default_wire_value.to_owned())
            })
            .unwrap_or_default()
    };
    let modified = |key: &str| -> bool {
        overrides
            .get(key)
            .is_some_and(|token| *token != origin_token(key))
    };
    let fixed = visible_options(category, is_part);
    let mut categories = Vec::new();
    if fixed.is_empty() {
        for (name, options) in all_visible_options(is_part) {
            let options: Vec<ObjectTableSideOption> = options
                .into_iter()
                .filter(|option| modified(option.key))
                .map(|option| ObjectTableSideOption {
                    key: option.key.to_owned(),
                    label: option.label.map(str::to_owned),
                    priority: option.priority,
                    modified: true,
                })
                .collect();
            if !options.is_empty() {
                categories.push(ObjectTableSideCategory { name, options });
            }
        }
    } else {
        categories.push(ObjectTableSideCategory {
            name: if category == CATEGORY_ALL {
                category.to_owned()
            } else {
                category.to_owned()
            },
            options: fixed
                .into_iter()
                .map(|option| ObjectTableSideOption {
                    key: option.key.to_owned(),
                    label: option.label.map(str::to_owned),
                    priority: option.priority,
                    modified: modified(option.key),
                })
                .collect(),
        });
    }
    Ok(ObjectTableSidePanel {
        categories,
        inherited,
        overrides,
    })
}
