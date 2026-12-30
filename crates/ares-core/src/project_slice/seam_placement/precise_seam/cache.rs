//! Modifier slice cache (`SeamPlacer.cpp:2131-2147`,
//! `PrintObjectSlice.cpp:1798-1810`): slice each precise-seam volume
//! once per resolved object at the object's layer heights, in the
//! centered sliced frame the perimeter candidates live in. Strong
//! volumes keep model order; the weak list is reversed so
//! application runs lowest priority first
//! (`PreciseSeam.cpp:535-566`).

use std::borrow::Cow;

use crate::{
    CancelToken, ProjectObject, ProjectVolume, SliceError, Transform3d, geometry::CoordinateScale,
    mesh_slicer::slice_mesh_ex, project::PreciseSeamType,
};

use super::{ModifierRegions, StrongModifier, WeakModifier, prepare_modifier_regions};

fn is_strong(mode: PreciseSeamType) -> bool {
    matches!(
        mode,
        PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right
    )
}

/// Slice every precise-seam volume of `object` at `layer_zs`
/// (physical layer slice_z values, mm) under `object_transform` (the
/// centered sliced transform), XY prescaled to scaled coordinates like
/// the regular volume slicing in `raw_intersections`. Returns strong
/// modifiers in model order and weak modifiers in application order
/// (reversed model order).
pub(in crate::project_slice) fn modifier_slices(
    object: &ProjectObject,
    (source_object_index, object_transform): (usize, Transform3d),
    scale: CoordinateScale,
    layer_zs: &[f32],
    cancel: &CancelToken,
) -> Result<(Vec<StrongModifier>, Vec<WeakModifier>), SliceError> {
    let mut strong = Vec::new();
    let mut weak = Vec::new();
    if layer_zs.is_empty() {
        return Ok((strong, weak));
    }
    for (volume_index, volume) in object.volumes().iter().enumerate() {
        let Some(mode) = volume.precise_seam() else {
            continue;
        };
        let layers = slice_volume_layers(volume, object_transform, scale, layer_zs, cancel)?;
        let key = (source_object_index, volume_index);
        if is_strong(mode) {
            strong.push(StrongModifier { mode, key, layers });
        } else {
            weak.push(WeakModifier { mode, key, layers });
        }
    }
    // Weak modifiers use last-write-wins, so apply the
    // higher-priority (earlier in the object) ones last.
    weak.reverse();
    Ok((strong, weak))
}

fn slice_volume_layers(
    volume: &ProjectVolume,
    object_transform: Transform3d,
    scale: CoordinateScale,
    layer_zs: &[f32],
    cancel: &CancelToken,
) -> Result<Vec<ModifierRegions>, SliceError> {
    let mesh = volume.mesh();
    if mesh.triangles().is_empty() {
        return Ok(layer_zs.iter().map(|_| ModifierRegions::new()).collect());
    }
    let plane_transform = object_transform.then(volume.transform());
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    // PrintObjectSlice.cpp:118-123 via `slice_single_volume_regions`.
    let triangles = if plane_transform.rotation_determinant() < 0.0 {
        Cow::Owned(
            mesh.triangles()
                .iter()
                .map(|&[a, b, c]| [a, c, b])
                .collect::<Vec<_>>(),
        )
    } else {
        Cow::Borrowed(mesh.triangles())
    };
    let layers = slice_mesh_ex(
        (&vertices, &triangles),
        layer_zs,
        (plane_transform, scale),
        cancel,
    )?;
    Ok(layers
        .into_iter()
        .map(prepare_modifier_regions)
        .collect::<Vec<_>>())
}
