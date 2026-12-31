use serde::{Deserialize, Serialize, Serializer};

use super::{TextureBlendMode, TextureIsland, TextureProjectionMethod, TextureTileMethod};

pub(super) fn slot<S: Serializer>(value: &i32, serializer: S) -> Result<S::Ok, S::Error> {
    value.clamp(&0, &7).serialize(serializer)
}

pub(super) fn panel_mode<S: Serializer>(value: &i32, serializer: S) -> Result<S::Ok, S::Error> {
    value.clamp(&0, &1).serialize(serializer)
}

pub(super) fn tile_method<S: Serializer>(
    value: &TextureTileMethod,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let raw = match value {
        TextureTileMethod::Repeat => 0,
        TextureTileMethod::MirroredRepeat => 1,
    };
    raw.serialize(serializer)
}

pub(super) fn projection_method<S: Serializer>(
    value: &TextureProjectionMethod,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let raw = match value {
        TextureProjectionMethod::Triplanar => 0,
        TextureProjectionMethod::Cylindrical => 1,
        TextureProjectionMethod::Spherical => 2,
        TextureProjectionMethod::Lscm => 3,
        TextureProjectionMethod::ViewProjected => 4,
        TextureProjectionMethod::ModelUv => 5,
    };
    raw.serialize(serializer)
}

pub(super) fn blend_mode<S: Serializer>(
    value: &TextureBlendMode,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let raw = match value {
        TextureBlendMode::Add => 0,
        TextureBlendMode::Subtract => 1,
        TextureBlendMode::Multiply => 2,
        TextureBlendMode::Divide => 3,
        TextureBlendMode::Override => 4,
    };
    raw.serialize(serializer)
}

pub(super) fn seam_edges<S: Serializer>(
    edges: &[(i32, i32)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let flat: Vec<i32> = edges.iter().flat_map(|&(a, b)| [a, b]).collect();
    flat.serialize(serializer)
}

pub(super) fn islands<S: Serializer>(
    islands: &[TextureIsland],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(islands.iter())
}

pub(super) fn uv_overrides<S: Serializer>(
    overrides: &[(i32, [f32; 2])],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let rows: Vec<(i32, f32, f32)> = overrides
        .iter()
        .map(|&(key, uv)| (key, uv[0], uv[1]))
        .collect();
    rows.serialize(serializer)
}

pub(super) fn deserialize_tile_method<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<TextureTileMethod, D::Error> {
    Ok(match i64::deserialize(deserializer)? {
        1 => TextureTileMethod::MirroredRepeat,
        _ => TextureTileMethod::Repeat,
    })
}

pub(super) fn deserialize_projection_method<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<TextureProjectionMethod, D::Error> {
    Ok(match i64::deserialize(deserializer)? {
        1 => TextureProjectionMethod::Cylindrical,
        2 => TextureProjectionMethod::Spherical,
        3 => TextureProjectionMethod::Lscm,
        4 => TextureProjectionMethod::ViewProjected,
        5 => TextureProjectionMethod::ModelUv,
        _ => TextureProjectionMethod::Triplanar,
    })
}

pub(super) fn deserialize_blend_mode<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<TextureBlendMode, D::Error> {
    Ok(match i64::deserialize(deserializer)? {
        1 => TextureBlendMode::Subtract,
        2 => TextureBlendMode::Multiply,
        3 => TextureBlendMode::Divide,
        4 => TextureBlendMode::Override,
        _ => TextureBlendMode::Add,
    })
}

pub(super) fn deserialize_seam_edges<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<(i32, i32)>, D::Error> {
    let flat = Vec::<i32>::deserialize(deserializer)?;
    Ok(flat
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[a, b]| (a, b))
        .collect())
}

pub(super) fn deserialize_islands<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<TextureIsland>, D::Error> {
    Vec::<TextureIsland>::deserialize(deserializer)
}

pub(super) fn deserialize_uv_overrides<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<(i32, [f32; 2])>, D::Error> {
    let rows = Vec::<(i32, f32, f32)>::deserialize(deserializer)?;
    Ok(rows.into_iter().map(|(key, u, v)| (key, [u, v])).collect())
}
