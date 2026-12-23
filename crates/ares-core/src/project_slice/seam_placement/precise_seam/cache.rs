//! Modifier slice cache (`SeamPlacer.cpp:2131-2147`,
//! `PrintObjectSlice.cpp:1798-1810`): slice each precise-seam volume
//! once per resolved object at the object's layer heights, in the
//! centered sliced frame the perimeter candidates live in. Strong
//! volumes keep model order; the weak list is reversed so
//! application runs lowest priority first
//! (`PreciseSeam.cpp:535-566`).

use std::borrow::Cow;

use crate::{
    CancelToken, Point3d, ProjectObject, ProjectVolume, SliceError, Transform3d,
    geometry::{CoordinateScale, ExPolygon, FillRule, union_ex},
    mesh_slicer::{
        chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
        slice_mesh_on_planes,
    },
    project::PreciseSeamType,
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
    let max_gap_scaled = scale
        .checked_scale(2.0)
        .expect("2 mm loop-repair radius must fit the selected coordinate scale");
    let slicing_transform = object_transform
        .then(volume.transform())
        .prescaled_xy(scale.factor());
    let vertices = transformed_vertices(mesh.vertices(), slicing_transform)?;
    // A left-handed slicing transform flips triangle winding before
    // slicing (`PrintObjectSlice.cpp:84-92`, as in `raw_intersections`).
    let triangles = if slicing_transform.linear_determinant() < 0.0 {
        Cow::Owned(
            mesh.triangles()
                .iter()
                .map(|&[a, b, c]| [a, c, b])
                .collect::<Vec<_>>(),
        )
    } else {
        Cow::Borrowed(mesh.triangles())
    };
    let topology = index_mesh_edges(&triangles)?;
    let plane_transform = object_transform.then(volume.transform());
    let plane_vertices = mesh
        .vertices()
        .iter()
        .map(|p| {
            let p = plane_transform.transform_point(Point3d::new(
                f64::from(p.x as f32),
                f64::from(p.y as f32),
                f64::from(p.z as f32),
            ));
            [p.x, p.y, p.z]
        })
        .collect::<Vec<_>>();
    let coplanar = coplanar_edges(&plane_vertices, &triangles, &topology, scale.factor());
    let layers = slice_mesh_on_planes(&vertices, &triangles, layer_zs, &topology, cancel)?;
    let mut regions: Vec<ModifierRegions> = Vec::with_capacity(layers.len());
    for lines in layers {
        let loops = make_loops(
            chain_lines_by_triangle_connectivity(lines, &coplanar),
            max_gap_scaled,
        );
        // Regular slicing mode unions loop polygons into ExPolygons
        // with holes (`pre_closing_unions::union_layer_polygons`).
        let expolygons: Vec<ExPolygon> =
            union_ex(loops.polygons(), FillRule::NonZero).map_err(|_| {
                SliceError::InvalidInput(
                    "precise seam modifier slice is outside the supported Clipper range".to_owned(),
                )
            })?;
        regions.push(prepare_modifier_regions(expolygons));
    }
    Ok(regions)
}

fn transformed_vertices(
    vertices: &[Point3d],
    transform: Transform3d,
) -> Result<Vec<[f32; 3]>, SliceError> {
    // Same recipe as `raw_intersections::transformed_vertices`.
    vertices
        .iter()
        .map(|vertex| {
            let transformed = transform.transform_point_f32(*vertex);
            let xy_is_valid = transformed[..2]
                .iter()
                .copied()
                .all(|value| (i64::MIN as f64..-(i64::MIN as f64)).contains(&f64::from(value)));
            if xy_is_valid && transformed[2].is_finite() {
                Ok(transformed)
            } else {
                Err(SliceError::InvalidInput(
                    "project mesh slicing coordinate is nonfinite or outside the scaled coordinate range"
                        .to_owned(),
                ))
            }
        })
        .collect()
}
