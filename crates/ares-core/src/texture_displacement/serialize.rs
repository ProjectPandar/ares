use serde::{Serialize, Serializer};

use super::{TextureBlendMode, TextureIsland, TextureProjectionMethod, TextureTileMethod};

pub(super) fn slot<S: Serializer>(value: &i32, serializer: S) -> Result<S::Ok, S::Error> {
    value.clamp(&0, &7).serialize(serializer)
}

pub(super) fn active_slot<S: Serializer>(value: &i32, serializer: S) -> Result<S::Ok, S::Error> {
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
