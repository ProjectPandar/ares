//! Modifier slice cache (`SeamPlacer.cpp:2131-2147`,
//! `PrintObjectSlice.cpp:1798-1810`): slice each strong precise-seam volume
//! once per resolved object at the object's layer heights, in the centered
//! sliced frame the perimeter candidates live in.

use std::borrow::Cow;

use crate::{
    CancelToken, Point3d, ProjectObject, SliceError, Transform3d,
    geometry::{CoordinateScale, ExPolygon, FillRule, union_ex},
    mesh_slicer::{
        chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
        slice_mesh_on_planes,
    },
    project::PreciseSeamType,
};

use super::{ModifierRegions, StrongModifier, prepare_modifier_regions};

/// `PreciseSeam::init_precise_seam_data` strong half
/// (`PreciseSeam.cpp:549-566`): strong volumes in model order.
fn strong_modes(object: &ProjectObject) -> Vec<PreciseSeamType> {
    object
        .volumes()
        .iter()
        .filter_map(|volume| volume.precise_seam())
        .filter(|mode| {
            matches!(
                mode,
                PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right
            )
        })
        .collect()
}

/// Slice every strong precise-seam volume of `object` at `layer_zs`
/// (physical layer slice_z values, mm) under `object_transform` (the
/// centered sliced transform), XY prescaled to scaled coordinates like
/// the regular volume slicing in `raw_intersections`.
pub(in crate::project_slice) fn strong_modifier_slices(
    object: &ProjectObject,
    object_transform: Transform3d,
    scale: CoordinateScale,
    layer_zs: &[f32],
    cancel: &CancelToken,
) -> Result<Vec<StrongModifier>, SliceError> {
    let modes = strong_modes(object);
    if modes.is_empty() || layer_zs.is_empty() {
        return Ok(Vec::new());
    }
    let max_gap_scaled = scale
        .checked_scale(2.0)
        .expect("2 mm loop-repair radius must fit the selected coordinate scale");
    let mut volumes = object
        .volumes()
        .iter()
        .filter(|volume| {
            volume.precise_seam().is_some_and(|mode| {
                matches!(
                    mode,
                    PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right
                )
            })
        })
        .peekable();
    let mut result = Vec::with_capacity(modes.len());
    for mode in modes {
        let volume = volumes.next().expect("mode/volume lists agree");
        let mesh = volume.mesh();
        if mesh.triangles().is_empty() {
            result.push(StrongModifier {
                mode,
                layers: layer_zs.iter().map(|_| ModifierRegions::new()).collect(),
            });
            continue;
        }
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
            let expolygons: Vec<ExPolygon> = union_ex(loops.polygons(), FillRule::NonZero)
                .map_err(|_| {
                    SliceError::InvalidInput(
                        "precise seam modifier slice is outside the supported Clipper range"
                            .to_owned(),
                    )
                })?;
            regions.push(prepare_modifier_regions(expolygons));
        }
        result.push(StrongModifier {
            mode,
            layers: regions,
        });
    }
    Ok(result)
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
