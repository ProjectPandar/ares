//! Texture displacement project data (`Model.hpp:921-982`, `Format/bbs_3mf.cpp:359-365,
//! 2100-2105, 3357-3388, 7808-7821, 8275-8302`, `TextureDisplacement.cpp:5768-5978`).
//!
//! The stored JSON is validated and normalised to the original `to_json` shape so every field
//! the window writes survives open/save and wrong-typed scalars take their struct defaults.
//! Recoverable loader failures follow `bbs_3mf.cpp:3350-3388`: they become log lines and the
//! project still opens. The PNG bytes are keyed by layer entry; on export the volume's Native
//! `ObjectBase` id names the archive members and `path_in_3mf` is rewritten to those names.

use serde_json::{Map, Value};

use super::{ProjectArchive, ProjectObject};

pub(crate) const TEXTURE_DISPLACEMENT_MAX_LAYERS: usize = 8;
const TEXTURE_DISPLACEMENT_DIR: &str = "Metadata/texture_displacement/";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextureDisplacement {
    json: Value,
    images: Vec<Option<Vec<u8>>>,
    native_volume_id: u32,
}

impl TextureDisplacement {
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
            images.push(Some(bytes.clone()));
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
fn canonicalize(raw: &Value) -> Result<Value, ()> {
    let root = raw.as_object().ok_or(())?;
    let mut out = Map::new();
    out.insert("version".into(), Value::from(1));
    out.insert("options".into(), canonical_options(root.get("options")));
    let layers = match root.get("layers") {
        Some(Value::Array(items)) => {
            let mut layers = Vec::new();
            for item in items {
                let Some(object) = item.as_object() else {
                    continue;
                };
                layers.push(canonical_layer(object)?);
            }
            layers
        }
        _ => Vec::new(),
    };
    out.insert("layers".into(), Value::Array(layers));
    Ok(Value::Object(out))
}

fn canonical_options(raw: Option<&Value>) -> Value {
    let empty = Map::new();
    let j = raw.and_then(Value::as_object).unwrap_or(&empty);
    let mut out = Map::new();
    out.insert(
        "displace_border".into(),
        Value::Bool(read_bool(j, "displace_border", true)),
    );
    out.insert(
        "smooth_enabled".into(),
        Value::Bool(read_bool(j, "smooth_enabled", false)),
    );
    out.insert(
        "smooth_strength".into(),
        float(read_f32(j, "smooth_strength", 0.3)),
    );
    out.insert(
        "smooth_iterations".into(),
        Value::from(read_i64(j, "smooth_iterations", 2)),
    );
    out.insert(
        "smooth_skip_border".into(),
        Value::Bool(read_bool(j, "smooth_skip_border", true)),
    );
    out.insert(
        "pipeline_v2".into(),
        Value::Bool(read_bool(j, "pipeline_v2", true)),
    );
    out.insert(
        "v2_refine_mm".into(),
        float(read_f32(j, "v2_refine_mm", 0.0)),
    );
    out.insert(
        "v2_regularize".into(),
        Value::Bool(read_bool(j, "v2_regularize", false)),
    );
    out.insert(
        "v2_max_triangles_k".into(),
        Value::from(read_i64(j, "v2_max_triangles_k", -1)),
    );
    out.insert(
        "v2_relocate".into(),
        Value::Bool(read_bool(j, "v2_relocate", false)),
    );
    out.insert(
        "v2_flip_edges".into(),
        Value::Bool(read_bool(j, "v2_flip_edges", true)),
    );
    out.insert(
        "color_mix_enabled".into(),
        Value::Bool(read_bool(j, "color_mix_enabled", true)),
    );
    out.insert(
        "color_despeckle".into(),
        Value::from(read_i64(j, "color_despeckle", 2)),
    );
    out.insert(
        "color_mix_count".into(),
        Value::from(read_i64(j, "color_mix_count", 8)),
    );
    let active = read_i64(j, "active_slot", 0).clamp(0, 7);
    let panel = read_i64(j, "panel_mode", 0).clamp(0, 1);
    out.insert("active_slot".into(), Value::from(active));
    out.insert("panel_mode".into(), Value::from(panel));
    Value::Object(out)
}

fn canonical_layer(j: &Map<String, Value>) -> Result<Value, ()> {
    let slot = j.get("slot").and_then(Value::as_i64).ok_or(())?;
    if !(0..TEXTURE_DISPLACEMENT_MAX_LAYERS as i64).contains(&slot) {
        return Err(());
    }
    let mut out = Map::new();
    out.insert("slot".into(), Value::from(slot));
    out.insert("name".into(), Value::String(read_string(j, "name")));
    out.insert("path".into(), Value::String(read_string(j, "path")));
    out.insert(
        "path_in_3mf".into(),
        Value::String(read_string(j, "path_in_3mf")),
    );
    out.insert("depth_mm".into(), float(read_f32(j, "depth_mm", 0.4)));
    out.insert(
        "tiling_scale".into(),
        float(read_f32(j, "tiling_scale", 12.5)),
    );
    out.insert(
        "rotation_deg".into(),
        float(read_f32(j, "rotation_deg", 0.0)),
    );
    out.insert("offset".into(), vec2(j.get("offset"), [0.0, 0.0])?);
    out.insert("invert".into(), Value::Bool(read_bool(j, "invert", false)));
    out.insert("midlevel".into(), float(read_f32(j, "midlevel", 0.0)));
    out.insert("smoothing".into(), float(read_f32(j, "smoothing", 0.0)));
    out.insert(
        "edge_smoothing".into(),
        Value::Bool(read_bool(j, "edge_smoothing", false)),
    );
    out.insert(
        "edge_smoothing_amount".into(),
        float(read_f32(j, "edge_smoothing_amount", 0.5)),
    );
    out.insert(
        "auto_connect_islands".into(),
        Value::Bool(read_bool(j, "auto_connect_islands", true)),
    );
    out.insert(
        "tile_enabled".into(),
        Value::Bool(read_bool(j, "tile_enabled", true)),
    );
    let tile_method = read_enum(j, "tile_method", 0);
    let projection = read_enum(j, "projection_method", 0).clamp(0, 4);
    let blend = read_enum(j, "blend_mode", 0);
    out.insert("tile_method".into(), Value::from(tile_method));
    out.insert("projection_method".into(), Value::from(projection));
    out.insert("blend_mode".into(), Value::from(blend));
    out.insert(
        "color_enabled".into(),
        Value::Bool(read_bool(j, "color_enabled", false)),
    );
    out.insert(
        "lscm_seam_angle_deg".into(),
        float(read_f32(j, "lscm_seam_angle_deg", 30.0)),
    );
    out.insert(
        "island_padding_mm".into(),
        float(read_f32(j, "island_padding_mm", -1.0)),
    );
    out.insert(
        "view_project_right".into(),
        vec3(j.get("view_project_right"), [1.0, 0.0, 0.0])?,
    );
    out.insert(
        "view_project_up".into(),
        vec3(j.get("view_project_up"), [0.0, 1.0, 0.0])?,
    );
    out.insert(
        "view_project_projective".into(),
        Value::Bool(read_bool(j, "view_project_projective", false)),
    );
    out.insert(
        "view_project_matrix".into(),
        matrix(j.get("view_project_matrix"))?,
    );
    out.insert(
        "lscm_seam_edges".into(),
        seam_edges(j.get("lscm_seam_edges"))?,
    );
    out.insert("islands".into(), islands(j.get("islands"))?);
    out.insert(
        "island_groups".into(),
        island_groups(j.get("island_groups")),
    );
    out.insert(
        "lscm_uv_overrides".into(),
        uv_overrides(j.get("lscm_uv_overrides"))?,
    );
    Ok(Value::Object(out))
}

fn read_string(j: &Map<String, Value>, key: &str) -> String {
    j.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn read_bool(j: &Map<String, Value>, key: &str, default: bool) -> bool {
    j.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn read_i64(j: &Map<String, Value>, key: &str, default: i64) -> i64 {
    j.get(key).and_then(Value::as_i64).unwrap_or(default)
}

fn read_enum(j: &Map<String, Value>, key: &str, default: i64) -> i64 {
    j.get(key).and_then(Value::as_i64).unwrap_or(default)
}

fn read_f32(j: &Map<String, Value>, key: &str, default: f32) -> f32 {
    j.get(key)
        .and_then(Value::as_f64)
        .map_or(default, |value| value as f32)
}

fn float(value: f32) -> Value {
    Value::from(f64::from(value))
}

fn number(value: &Value) -> Result<f32, ()> {
    value.as_f64().map(|v| v as f32).ok_or(())
}

fn vec2(raw: Option<&Value>, default: [f32; 2]) -> Result<Value, ()> {
    let Some(value) = raw else {
        return Ok(Value::Array(default.into_iter().map(float).collect()));
    };
    let Some(items) = value.as_array().filter(|items| items.len() == 2) else {
        return Ok(Value::Array(default.into_iter().map(float).collect()));
    };
    let x = number(&items[0])?;
    let y = number(&items[1])?;
    Ok(Value::Array(vec![float(x), float(y)]))
}

fn vec3(raw: Option<&Value>, default: [f32; 3]) -> Result<Value, ()> {
    let Some(value) = raw else {
        return Ok(Value::Array(default.into_iter().map(float).collect()));
    };
    let Some(items) = value.as_array().filter(|items| items.len() == 3) else {
        return Ok(Value::Array(default.into_iter().map(float).collect()));
    };
    let mut out = Vec::with_capacity(3);
    for item in items {
        out.push(float(number(item)?));
    }
    Ok(Value::Array(out))
}

fn matrix(raw: Option<&Value>) -> Result<Value, ()> {
    let Some(items) = raw
        .and_then(Value::as_array)
        .filter(|items| items.len() == 12)
    else {
        return Ok(Value::Array((0..12).map(|_| float(0.0)).collect()));
    };
    let mut out = Vec::with_capacity(12);
    for item in items {
        out.push(float(number(item)?));
    }
    Ok(Value::Array(out))
}

fn seam_edges(raw: Option<&Value>) -> Result<Value, ()> {
    let Some(items) = raw.and_then(Value::as_array) else {
        return Ok(Value::Array(Vec::new()));
    };
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < items.len() {
        out.push(Value::from(items[index].as_i64().ok_or(())?));
        out.push(Value::from(items[index + 1].as_i64().ok_or(())?));
        index += 2;
    }
    Ok(Value::Array(out))
}

fn islands(raw: Option<&Value>) -> Result<Value, ()> {
    let Some(items) = raw.and_then(Value::as_array) else {
        return Ok(Value::Array(Vec::new()));
    };
    let mut out = Vec::new();
    for item in items {
        let Some(values) = item.as_array().filter(|values| values.len() == 4) else {
            continue;
        };
        let mut island = Vec::with_capacity(4);
        for value in values {
            island.push(float(number(value)?));
        }
        out.push(Value::Array(island));
    }
    Ok(Value::Array(out))
}

fn island_groups(raw: Option<&Value>) -> Value {
    let Some(items) = raw.and_then(Value::as_array) else {
        return Value::Array(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(value) = item.as_i64() else {
            return Value::Array(Vec::new());
        };
        out.push(Value::from(value));
    }
    Value::Array(out)
}

fn uv_overrides(raw: Option<&Value>) -> Result<Value, ()> {
    let Some(items) = raw.and_then(Value::as_array) else {
        return Ok(Value::Array(Vec::new()));
    };
    let mut out = Vec::new();
    for item in items {
        let Some(values) = item.as_array().filter(|values| values.len() == 3) else {
            continue;
        };
        out.push(Value::Array(vec![
            Value::from(values[0].as_i64().ok_or(())?),
            float(number(&values[1])?),
            float(number(&values[2])?),
        ]));
    }
    Ok(Value::Array(out))
}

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
