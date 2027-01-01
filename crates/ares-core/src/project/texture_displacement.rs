//! Texture displacement project data (`Model.hpp:921-982`, `Format/bbs_3mf.cpp:359-365,
//! 2100-2105, 3357-3388, 7808-7821, 8275-8302`, `TextureDisplacement.cpp:5768-5978`).
//!
//! The stored JSON is validated and normalised to the original `to_json` shape so every field
//! the window writes survives open/save and wrong-typed scalars take their struct defaults.
//! Recoverable loader failures follow `bbs_3mf.cpp:3350-3388`: they become log lines and the
//! project still opens. The PNG bytes are keyed by layer entry; on export the volume's Native
//! `ObjectBase` id names the archive members and `path_in_3mf` is rewritten to those names.

use serde_json::{Map, Value};
use std::sync::Arc;

use super::{ProjectArchive, ProjectObject};

mod canonical;
mod typed;
use canonical::canonicalize;

pub(crate) const TEXTURE_DISPLACEMENT_MAX_LAYERS: usize = 8;
const TEXTURE_DISPLACEMENT_DIR: &str = "Metadata/texture_displacement/";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextureDisplacement {
    json: Value,
    images: Vec<Option<Arc<crate::texture_displacement::LayerImage>>>,
    native_volume_id: u32,
}

impl TextureDisplacement {
    pub(crate) fn new_typed(
        options: &crate::texture_displacement::TextureDisplacementOptions,
        layers: &[crate::texture_displacement::TextureDisplacementLayer],
        native_volume_id: u32,
    ) -> Self {
        let mut texture = Self {
            json: Value::Object(Map::new()),
            images: Vec::new(),
            native_volume_id,
        };
        texture.replace(options, layers);
        texture
    }

    pub(crate) fn native_volume_id(&self) -> u32 {
        self.native_volume_id
    }

    pub(crate) fn has_layers(&self) -> bool {
        self.json
            .get("layers")
            .and_then(Value::as_array)
            .is_some_and(|layers| !layers.is_empty())
    }

    /// Reads every `Metadata/texture_displacement/*` member once (first successful member of a
    /// duplicate name wins, `bbs_3mf.cpp:2103`) and attaches the JSON and PNG bytes to volumes
    /// whose metadata names that JSON path. Returns the original's recoverable `add_error`
    /// messages; a broken entry never refuses the project (`bbs_3mf.cpp:3350-3388`).
    pub(crate) fn load(
        archive: &mut ProjectArchive<'_>,
        objects: &mut [ProjectObject],
    ) -> Vec<String> {
        let texture_entries: Vec<(usize, String)> = archive
            .visible_entries()
            .filter_map(|(index, path)| {
                let name = path.as_str();
                name.get(..TEXTURE_DISPLACEMENT_DIR.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(TEXTURE_DISPLACEMENT_DIR))
                    .then(|| (index, name.to_owned()))
            })
            .collect();
        let mut errors = Vec::new();
        let mut files = std::collections::BTreeMap::new();
        for (index, name) in texture_entries {
            match archive.read_index(index) {
                Ok(bytes) => {
                    files.entry(name).or_insert(bytes);
                }
                Err(_) => errors.push("Error while reading texture displacement data".to_owned()),
            }
        }
        let volume_ids: Vec<u32> = (0..objects.iter().map(|object| object.volumes.len()).sum())
            .map(|ordinal| {
                crate::project::domain::object_id::ObjectIdCounter::loaded_volume_id(
                    objects, ordinal,
                )
            })
            .collect();
        let mut ordinal = 0usize;
        for object in objects.iter_mut() {
            for volume in object.volumes.iter_mut() {
                attach_volume(volume, &files, &mut errors, volume_ids[ordinal]);
                ordinal += 1;
            }
        }
        errors
    }

    /// Writes the layer PNGs then the JSON (`bbs_3mf.cpp:8283-8300`) under `volume_id`.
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
                Some(image) if !image.bytes().is_empty() => {
                    let path = format!("{TEXTURE_DISPLACEMENT_DIR}{volume_id}_{slot}.png");
                    members.push((path.clone(), image.bytes().to_vec()));
                    path
                }
                _ => String::new(),
            };
            layer["path_in_3mf"] = Value::String(path);
        }
        let json_path = format!("{TEXTURE_DISPLACEMENT_DIR}{volume_id}.json");
        members.push((
            json_path.clone(),
            crate::project::json_float::compact_json_with_nlohmann_floats(&json)
                .expect("JSON value serializes"),
        ));
        (json_path, members)
    }
}

fn attach_volume(
    volume: &mut super::ProjectVolume,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    errors: &mut Vec<String>,
    native_volume_id: u32,
) {
    let Some(json_path) = volume.take_texture_displacement_path() else {
        return;
    };
    let Some(json_bytes) = files.get(&json_path) else {
        errors.push(format!("Missing texture displacement data: {json_path}"));
        return;
    };
    let Ok(raw) = serde_json::from_slice::<Value>(json_bytes) else {
        errors.push(format!("Malformed texture displacement data: {json_path}"));
        return;
    };
    let Ok(json) = canonicalize(&raw) else {
        errors.push(format!("Malformed texture displacement data: {json_path}"));
        return;
    };
    let layers = json
        .get("layers")
        .and_then(Value::as_array)
        .expect("canonical layers");
    let mut images = Vec::with_capacity(layers.len());
    for layer in layers {
        let path = layer
            .get("path_in_3mf")
            .and_then(Value::as_str)
            .unwrap_or("");
        if path.is_empty() {
            images.push(None);
        } else if let Some(bytes) = files.get(path) {
            images.push(Some(crate::texture_displacement::LayerImage::new(
                bytes.clone(),
            )));
        } else {
            errors.push(format!("Missing texture displacement image: {path}"));
            images.push(None);
        }
    }
    volume.set_texture_displacement(TextureDisplacement {
        json,
        images,
        native_volume_id,
    });
}

/// `texture_displacement_layers_from_json` (`TextureDisplacement.cpp:5854-5978`) validation
/// rules, producing the canonical object `texture_displacement_layers_to_json` writes.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_uses_nlohmann_number_text() {
        let raw = serde_json::json!({
            "version": 1,
            "options": {},
            "layers": [{
                "slot": 0,
                "depth_mm": 0.00001234,
                "offset": [1e-7, 0.00001234],
                "view_project_matrix": [1e-7, 0.00001234, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
            }]
        });
        let texture = TextureDisplacement {
            json: canonicalize(&raw).unwrap(),
            images: vec![None],
            native_volume_id: 13,
        };
        let (_, members) = texture.write(13);
        let text = String::from_utf8(members[0].1.clone()).unwrap();
        assert!(
            text.contains("\"depth_mm\":1.2339999557298142e-05"),
            "{text}"
        );
        assert!(
            text.contains("\"offset\":[1.0000000116860974e-07,1.2339999557298142e-05]"),
            "{text}"
        );
        assert!(
            text.contains(
                "\"view_project_matrix\":[1.0000000116860974e-07,1.2339999557298142e-05,"
            ),
            "{text}"
        );
    }
}
