use crate::texture_displacement::{TextureBlendMode, TextureIsland, TextureProjectionMethod};
use serde_json::{Map, Value};

pub(super) fn string(j: &Map<String, Value>, key: &str) -> String {
    j.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn bool(j: &Map<String, Value>, key: &str, default: bool) -> bool {
    j.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub(super) fn f32(j: &Map<String, Value>, key: &str, default: f32) -> f32 {
    j.get(key)
        .and_then(Value::as_f64)
        .map_or(default, |value| value as f32)
}

pub(super) fn i64(j: &Map<String, Value>, key: &str, default: i64) -> i64 {
    j.get(key).and_then(Value::as_i64).unwrap_or(default)
}

pub(super) fn vec2(value: Option<&Value>, default: [f32; 2]) -> [f32; 2] {
    value
        .and_then(Value::as_array)
        .filter(|items| items.len() == 2)
        .and_then(|items| Some([items[0].as_f64()? as f32, items[1].as_f64()? as f32]))
        .unwrap_or(default)
}

pub(super) fn vec3(value: Option<&Value>, default: [f32; 3]) -> [f32; 3] {
    value
        .and_then(Value::as_array)
        .filter(|items| items.len() == 3)
        .and_then(|items| {
            Some([
                items[0].as_f64()? as f32,
                items[1].as_f64()? as f32,
                items[2].as_f64()? as f32,
            ])
        })
        .unwrap_or(default)
}

pub(super) fn projection(raw: i64) -> TextureProjectionMethod {
    match raw {
        1 => TextureProjectionMethod::Cylindrical,
        2 => TextureProjectionMethod::Spherical,
        3 => TextureProjectionMethod::Lscm,
        4 => TextureProjectionMethod::ViewProjected,
        5 => TextureProjectionMethod::ModelUv,
        _ => TextureProjectionMethod::Triplanar,
    }
}

pub(super) fn projection_value(method: TextureProjectionMethod) -> i64 {
    match method {
        TextureProjectionMethod::Triplanar => 0,
        TextureProjectionMethod::Cylindrical => 1,
        TextureProjectionMethod::Spherical => 2,
        TextureProjectionMethod::Lscm => 3,
        TextureProjectionMethod::ViewProjected => 4,
        TextureProjectionMethod::ModelUv => 5,
    }
}

pub(super) fn blend_mode(raw: i64) -> TextureBlendMode {
    match raw {
        1 => TextureBlendMode::Subtract,
        2 => TextureBlendMode::Multiply,
        3 => TextureBlendMode::Divide,
        4 => TextureBlendMode::Override,
        _ => TextureBlendMode::Add,
    }
}

pub(super) fn parse_matrix(j: &Map<String, Value>) -> [f32; 12] {
    let matrix = j.get("view_project_matrix").and_then(Value::as_array);
    std::array::from_fn(|index| {
        matrix
            .and_then(|items| items.get(index))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32
    })
}

pub(super) fn parse_edges(j: &Map<String, Value>, out: &mut Vec<(i32, i32)>) {
    let Some(edges) = j.get("lscm_seam_edges").and_then(Value::as_array) else {
        return;
    };
    for pair in edges.as_chunks::<2>().0 {
        if let (Some(a), Some(b)) = (pair[0].as_i64(), pair[1].as_i64()) {
            out.push((a as i32, b as i32));
        }
    }
}

pub(super) fn parse_islands(j: &Map<String, Value>, out: &mut Vec<TextureIsland>) {
    let Some(islands) = j.get("islands").and_then(Value::as_array) else {
        return;
    };
    for island in islands {
        let Some(v) = island.as_array().filter(|v| v.len() == 4) else {
            continue;
        };
        let n = |i: usize| v[i].as_f64().unwrap_or(0.0) as f32;
        out.push(TextureIsland {
            offset: [n(0), n(1)],
            rotation_deg: n(2),
            scale: n(3),
        });
    }
}

pub(super) fn parse_groups(j: &Map<String, Value>, out: &mut Vec<i32>) {
    if let Some(groups) = j.get("island_groups").and_then(Value::as_array) {
        *out = groups
            .iter()
            .filter_map(|v| v.as_i64().map(|x| x as i32))
            .collect();
    }
}

pub(super) fn parse_overrides(j: &Map<String, Value>, out: &mut Vec<(i32, [f32; 2])>) {
    let Some(overrides) = j.get("lscm_uv_overrides").and_then(Value::as_array) else {
        return;
    };
    for item in overrides {
        let Some(v) = item.as_array().filter(|v| v.len() == 3) else {
            continue;
        };
        if let Some(key) = v[0].as_i64() {
            out.push((
                key as i32,
                [
                    v[1].as_f64().unwrap_or(0.0) as f32,
                    v[2].as_f64().unwrap_or(0.0) as f32,
                ],
            ));
        }
    }
}
