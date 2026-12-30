//! Texture displacement project data (`Model.hpp:921-982`, `Format/bbs_3mf.cpp:359-365,
//! 2100-2105, 3357-3388, 7808-7821, 8275-8302`, `TextureDisplacement.cpp:5768-5978`).
//!
//! The stored JSON is kept as a sorted JSON value so every field the original window
//! writes survives open/save; the PNG bytes are keyed by their layer entry. On export the
//! volume's Native `ObjectBase` id names the archive members, and the JSON's
//! `path_in_3mf` entries are rewritten to those names.

use serde_json::Value;

use super::{ProjectArchive, ProjectObject};
use crate::SliceError;

pub(crate) const TEXTURE_DISPLACEMENT_MAX_LAYERS: usize = 8;
const TEXTURE_DISPLACEMENT_DIR: &str = "Metadata/texture_displacement/";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextureDisplacement {
    json: Value,
    images: Vec<Option<Vec<u8>>>,
}

impl TextureDisplacement {
    pub(crate) fn has_layers(&self) -> bool {
        self.json
            .get("layers")
            .and_then(Value::as_array)
            .is_some_and(|layers| !layers.is_empty())
    }

    /// Reads every `Metadata/texture_displacement/*` member once and attaches the JSON and
    /// PNG bytes to volumes whose metadata names that JSON path.
    pub(crate) fn load(
        archive: &mut ProjectArchive<'_>,
        objects: &mut [ProjectObject],
    ) -> Result<(), SliceError> {
        let texture_entries: Vec<(usize, String)> = archive
            .visible_entries()
            .filter_map(|(index, path)| {
                let name = path.as_str();
                name.get(..TEXTURE_DISPLACEMENT_DIR.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(TEXTURE_DISPLACEMENT_DIR))
                    .then(|| (index, name.to_owned()))
            })
            .collect();
        let mut files = std::collections::BTreeMap::new();
        for (index, name) in texture_entries {
            let bytes = archive
                .read_index(index)
                .map_err(|_| invalid("Error while reading texture displacement data"))?;
            files.insert(name, bytes);
        }
        for object in objects.iter_mut() {
            for volume in object.volumes.iter_mut() {
                let Some(json_path) = volume.take_texture_displacement_path() else {
                    continue;
                };
                let json_bytes = files.get(&json_path).ok_or_else(|| {
                    invalid(format!("Missing texture displacement data: {json_path}"))
                })?;
                let json: Value = serde_json::from_slice(json_bytes).map_err(|_| {
                    invalid(format!("Malformed texture displacement data: {json_path}"))
                })?;
                let layers = validate_layers(&json, &json_path)?;
                let mut images = Vec::with_capacity(layers.len());
                for layer in layers {
                    let path = layer
                        .get("path_in_3mf")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if path.is_empty() {
                        images.push(None);
                    } else if let Some(bytes) = files.get(path) {
                        images.push(Some(bytes.clone()));
                    } else {
                        return Err(invalid(format!(
                            "Missing texture displacement image: {path}"
                        )));
                    }
                }
                volume.set_texture_displacement(TextureDisplacement { json, images });
            }
        }
        Ok(())
    }

    /// Writes the layer PNGs then the JSON (bbs_3mf.cpp:8283-8300) under `volume_id`.
    /// Returns the JSON archive path and the members in Native archive order.
    pub(crate) fn write(&self, volume_id: u32) -> (String, Vec<(String, Vec<u8>)>) {
        let mut json = self.json.clone();
        let layers = json
            .get_mut("layers")
            .and_then(Value::as_array_mut)
            .expect("validated layers");
        let mut members = Vec::new();
        for (index, layer) in layers.iter_mut().enumerate() {
            let slot = layer
                .get("slot")
                .and_then(Value::as_i64)
                .expect("validated slot");
            let path = match self.images.get(index).and_then(Option::as_ref) {
                Some(bytes) if !bytes.is_empty() => {
                    let path = format!("{TEXTURE_DISPLACEMENT_DIR}{volume_id}_{slot}.png");
                    members.push((path.clone(), bytes.clone()));
                    path
                }
                _ => String::new(),
            };
            layer["path_in_3mf"] = Value::String(path);
        }
        let json_path = format!("{TEXTURE_DISPLACEMENT_DIR}{volume_id}.json");
        members.push((
            json_path.clone(),
            serde_json::to_vec(&json).expect("JSON value serializes"),
        ));
        (json_path, members)
    }
}

fn validate_layers<'a>(json: &'a Value, json_path: &str) -> Result<&'a [Value], SliceError> {
    let root = json
        .as_object()
        .ok_or_else(|| invalid(format!("Malformed texture displacement data: {json_path}")))?;
    let Some(layers) = root.get("layers") else {
        return Ok(&[]);
    };
    let layers = layers
        .as_array()
        .ok_or_else(|| invalid(format!("Malformed texture displacement data: {json_path}")))?;
    for layer in layers {
        let object = layer
            .as_object()
            .ok_or_else(|| invalid(format!("Malformed texture displacement data: {json_path}")))?;
        let slot = object
            .get("slot")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(format!("Malformed texture displacement data: {json_path}")))?;
        if !(0..TEXTURE_DISPLACEMENT_MAX_LAYERS as i64).contains(&slot) {
            return Err(invalid(format!(
                "Malformed texture displacement data: {json_path}"
            )));
        }
    }
    Ok(layers)
}

fn invalid(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(reason.into())
}
