use super::super::loaded::loaded_catalog;
use super::choices::raw_strings;
use crate::{ProfileKind, SliceError};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct CustomFilament {
    pub name: String,
    pub id: String,
}

/// `update_custom_filaments` (`WebGuideDialog.cpp:157-218`): own filament
/// roots grouped by filament id; groups touching system/project presets or
/// Generic vendors stay hidden; roots with `base_id` are marked; the `null`
/// id group is listed last as `[Action Required]`.
pub fn update_custom_filaments(catalog_json: &str) -> Result<Vec<CustomFilament>, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Filament)?;
    let mut groups: BTreeMap<String, Vec<&super::super::collection::PresetRecord>> =
        BTreeMap::new();
    for record in collection.records.iter().filter(|record| !record.default) {
        if record.filament_id.is_empty() {
            continue;
        }
        groups
            .entry(record.filament_id.clone())
            .or_default()
            .push(record);
    }
    let mut rows = Vec::new();
    let mut delete_some = false;
    for (id, records) in groups {
        if id == "null" {
            delete_some = true;
        }
        let mut with_base_id = false;
        let mut hide = false;
        let mut name = String::new();
        for record in records {
            let from = loaded
                .catalog
                .selectable_position(ProfileKind::Filament, &record.name)
                .map(|position| loaded.catalog.document(position))
                .and_then(|document| document.fields.get("from"))
                .and_then(|value| value.token())
                .unwrap_or_default();
            if record.system || record.project_local || from.eq_ignore_ascii_case("project") {
                hide = true;
                break;
            }
            if !record.config.string("inherits").is_empty() {
                continue;
            }
            let base_id = loaded
                .catalog
                .selectable_position(ProfileKind::Filament, &record.name)
                .map(|position| loaded.catalog.document(position))
                .and_then(|document| document.fields.get("base_id"))
                .and_then(|value| value.token())
                .unwrap_or_default();
            if !base_id.is_empty() {
                with_base_id = true;
            }
            if !hide
                && raw_strings(record.config.0.get("filament_vendor"))
                    .first()
                    .is_some_and(|vendor| vendor == "Generic")
            {
                hide = true;
            }
            if name.is_empty() {
                name = record
                    .name
                    .find(" @")
                    .map_or(record.name.clone(), |index| record.name[..index].to_owned());
            }
        }
        if hide || name.is_empty() {
            continue;
        }
        rows.push(CustomFilament {
            name: if with_base_id {
                format!("[Action Required] {name}")
            } else {
                name
            },
            id,
        });
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    if delete_some {
        rows.push(CustomFilament {
            name: "[Action Required]".to_owned(),
            id: "null".to_owned(),
        });
    }
    Ok(rows)
}
