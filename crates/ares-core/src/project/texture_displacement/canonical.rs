//! `TextureDisplacement.cpp:5854-5978`: validation and canonical `to_json` shape.

use super::*;

pub(super) fn canonicalize(raw: &Value) -> Result<Value, ()> {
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
