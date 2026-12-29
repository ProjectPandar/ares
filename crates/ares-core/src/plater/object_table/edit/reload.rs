use std::collections::BTreeMap;

use crate::{Project, SliceError};

use crate::plater::object_table::values::same_value;

use super::super::values::ObjectTableRowRef;

pub(super) fn reload_category(
    project: &mut Project,
    row: ObjectTableRowRef,
    category: &str,
    global: &BTreeMap<String, String>,
) -> Result<(), SliceError> {
    let keys: &[&str] = match category {
        "Quality" => &["layer_height"],
        "Strength" => &["wall_loops", "sparse_infill_density"],
        "Support" => &["enable_support", "brim_type"],
        "Speed" => &["outer_wall_speed"],
        _ => return Ok(()),
    };
    let object_options = project.object_options(row.object);
    let volume_count = project.objects()[row.object].volumes().len();
    let volumes: Vec<usize> = match row.volume {
        Some(volume) => vec![volume],
        None => (0..volume_count).collect(),
    };
    for key in keys {
        if !crate::part_accepts(key) {
            continue;
        }
        let object_effective = object_options.get(*key).cloned().or_else(|| {
            global.get(*key).cloned().or_else(|| {
                crate::option_definition(key)
                    .map(|definition| definition.default_wire_value.to_owned())
            })
        });
        for &volume in &volumes {
            let options = project.volume_options(row.object, volume);
            let Some(part_token) = options.get(*key) else {
                continue;
            };
            let Some(object_token) = &object_effective else {
                continue;
            };
            if same_value(key, part_token, object_token) {
                project.set_volume_option(row.object, volume, key, None)?;
            }
        }
    }
    Ok(())
}
