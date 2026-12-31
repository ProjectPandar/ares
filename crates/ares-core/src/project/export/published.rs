//! `Plater::export_published_3mf` (`Plater.cpp:19816-19986`) and the
//! `MinimalPublished` branch of `_BBS_3MF_Exporter` (`bbs_3mf.cpp:6341,
//! 6772-6798, 7273-7325`).

use serde_json::json;

use crate::{
    Project, PublishedMaterialEntry, SliceError,
    profiles::published::{filter_published_config_raw, publish_normalize_material_entries_raw},
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::{ProjectExportMode, ProjectExtras, scene};

/// Input of one published export.
pub(crate) struct PublishedExportRequest<'a> {
    pub project: &'a Project,
    /// Current full config (`PresetBundle::full_config_secure`).
    pub raw: &'a ProjectSettingsRaw,
    pub published_keys: &'a [String],
    pub material_entries: &'a [PublishedMaterialEntry],
    pub auxiliary: &'a [(String, Vec<u8>)],
    pub pictures: Option<&'a crate::PlatePictures>,
}

/// The written archive and the normalization/newline notices the source logs.
pub struct PublishedExport {
    pub archive: Vec<u8>,
    pub notices: Vec<String>,
    pub warnings: Vec<String>,
}

/// Exports a `MinimalPublished` 3MF: metadata + filtered payload, no
/// `Metadata/project_settings.config`, no embedded presets, no slicer tags.
pub(crate) fn export_published_3mf(
    request: PublishedExportRequest<'_>,
) -> Result<PublishedExport, SliceError> {
    let mut entries = request.material_entries.to_vec();
    let mut notices = Vec::new();
    publish_normalize_material_entries_raw(&mut entries, request.raw.as_map(), &mut notices);

    let filtered =
        filter_published_config_raw(request.raw.as_map(), request.published_keys, &entries)?;
    let mut payload = String::new();
    let mut warnings = Vec::new();
    for (key, value) in filtered {
        let token = match value.option_token(&key).map_err(SliceError::InvalidInput)? {
            Some(token) => token,
            None if all_nil(&value) => {
                let count = match &value {
                    RawConfigValue::List(items) => items.len(),
                    _ => 1,
                };
                std::iter::repeat_n("nil", count)
                    .collect::<Vec<_>>()
                    .join(",")
            }
            None => continue,
        };
        if token.contains('\n') {
            warnings.push(format!(
                "publish: dropping key \"{key}\" from the published payload (value contains a newline)"
            ));
            continue;
        }
        payload.push_str(&key);
        payload.push_str(" = ");
        payload.push_str(&token);
        payload.push('\n');
    }

    let mut metadata = request.project.documents().model_metadata.clone();
    metadata.insert("orca_published".to_owned(), "1".to_owned());
    metadata.insert(
        "orca_published_keys".to_owned(),
        serde_json::to_string(request.published_keys)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?,
    );
    let material_json = entries
        .iter()
        .map(|entry| {
            json!({
                "material": {
                    "filament_type": entry.filament_type,
                    "filament_vendor": entry.filament_vendor,
                    "filament_id": entry.filament_id,
                    "setting_id": entry.setting_id,
                    "name": entry.preset_name,
                },
                "slot": entry.slot,
                "keys": entry.keys,
                "full": entry.full,
                "full_keys": entry.full_keys,
                "publish_type": entry.publish_type,
                "type": entry.publish_type_value,
                "publish_color": entry.publish_color,
                "color": entry.color,
            })
        })
        .collect::<Vec<_>>();
    metadata.insert(
        "orca_published_material_keys".to_owned(),
        serde_json::to_string(&material_json)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?,
    );
    metadata.insert("orca_published_config".to_owned(), payload);
    if let Some(layout) = layout_json(request.raw)? {
        metadata.insert("orca_published_extruder_layout".to_owned(), layout);
    }

    let archive = scene::write(
        request.project,
        request.raw,
        None,
        ProjectExtras {
            mode: ProjectExportMode::Published(&metadata),
            pictures: request.pictures,
            auxiliary: request.auxiliary,
            presets: &[],
        },
    )?;
    Ok(PublishedExport {
        archive,
        notices,
        warnings,
    })
}

fn all_nil(value: &RawConfigValue) -> bool {
    let RawConfigValue::List(items) = value else {
        return false;
    };
    !items.is_empty()
        && items.iter().all(|item| {
            matches!(item, RawConfigValue::Text(text) if text == "nil")
                || matches!(item, RawConfigValue::Null)
        })
}

fn list_tokens(raw: &ProjectSettingsRaw, key: &str) -> Option<Vec<String>> {
    let value = raw.get(key)?;
    let RawConfigValue::List(items) = value else {
        return None;
    };
    items
        .iter()
        .map(|item| match item {
            RawConfigValue::Text(text) => Some(text.clone()),
            other => other.token(),
        })
        .collect()
}

fn int_tokens(raw: &ProjectSettingsRaw, key: &str) -> Option<Vec<i64>> {
    list_tokens(raw, key)?
        .iter()
        .map(|token| token.parse().ok())
        .collect()
}

fn layout_json(raw: &ProjectSettingsRaw) -> Result<Option<String>, SliceError> {
    let Some(extruder_ids) = int_tokens(raw, "printer_extruder_id") else {
        return Ok(None);
    };
    let Some(variants) = list_tokens(raw, "printer_extruder_variant") else {
        return Ok(None);
    };
    let Some(print_extruder_ids) = int_tokens(raw, "print_extruder_id") else {
        return Ok(None);
    };
    let Some(print_variants) = list_tokens(raw, "print_extruder_variant") else {
        return Ok(None);
    };
    let layout = json!({
        "extruder_ids": extruder_ids,
        "variants": variants,
        "print_extruder_ids": print_extruder_ids,
        "print_variants": print_variants,
    });
    Ok(Some(serde_json::to_string(&layout).map_err(|error| {
        SliceError::InvalidInput(error.to_string())
    })?))
}

/// `bbs_3mf_is_published` (`bbs_3mf.cpp:9621-9734`): reads only the root
/// model metadata and stops at the first `orca_published` entry.
pub fn is_published_3mf_archive(input: &[u8]) -> bool {
    crate::project::load::is_published_3mf_archive(input)
}
