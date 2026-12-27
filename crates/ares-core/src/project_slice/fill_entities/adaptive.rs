//! Adaptive/support cubic sparse infill entry (`FillAdaptive.cpp:1483`,
//! `PrintObject.cpp:984`, `:275-356`).
use crate::project_slice::perimeters::classic::materialize::Polyline3;

mod body_layout;
mod body_mesh;
mod body_trees;
pub(in crate::project_slice) mod line_spacing;
mod preparation;
pub(in crate::project_slice) use preparation::{
    ObjectSpacing, SupportPreparation, object_spacings, object_spacings_with_nozzles,
    prepare_octrees,
};

use crate::{
    Point3d, ProjectObject, SliceError, Transform3d,
    fill::adaptive::{OctreeKind, filler, octree},
    geometry::CoordinateScale,
    project::effective_config::types::ResolvedPrintObjectConfig,
    project_slice::group_fills::SurfaceFill,
    project_slice::perimeters::classic::traversal::types::PreparedPostClassicTraversal,
};

use super::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities};

/// Object inputs for the adaptive octree (`FillAdaptive.cpp:1483`,
/// `PrintObject.cpp:275-356,984`).
pub(in crate::project_slice) struct AdaptiveObject<'a> {
    traversal: &'a PreparedPostClassicTraversal,
    object_index: usize,
    layer_index: usize,
    line_spacing: f64,
    object_spacing: &'a ObjectSpacing,
}

impl<'a> AdaptiveObject<'a> {
    pub(in crate::project_slice) fn new(
        traversal: &'a PreparedPostClassicTraversal,
        (object_index, layer_index): (usize, usize),
        line_spacing: f64,
        object_spacing: &'a ObjectSpacing,
    ) -> Self {
        Self {
            traversal,
            object_index,
            layer_index,
            line_spacing,
            object_spacing,
        }
    }

    fn octree_for_fill(
        &self,
        kind: OctreeKind,
        expolygon: &crate::geometry::ExPolygon,
    ) -> Result<std::sync::Arc<octree::Octree>, SliceError> {
        if let Some(trees) = self.object_spacing.body_trees.get() {
            let islands =
                body_trees::layer_islands(self.traversal, self.object_index, self.layer_index);
            return trees
                .for_fill(
                    (self.line_spacing, kind == OctreeKind::Support),
                    self.layer_index,
                    islands,
                    expolygon,
                )
                .map_err(clipper_error);
        }
        octree_for(self.traversal, self.object_index, kind, self.line_spacing)
    }
}

pub(super) struct LayerGeometry {
    pub(super) print_z: f64,
    pub(super) layer_id: usize,
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    fill: SurfaceFill,
    LayerGeometry { print_z, layer_id }: LayerGeometry,
    adaptive: AdaptiveObject<'_>,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let kind = octree_kind(fill.params.pattern);
    for expolygon in &fill.expolygons {
        let octree = adaptive.octree_for_fill(kind, expolygon)?;
        let mut polylines = Vec::new();
        // `Fill::fill_surface` (`FillBase.cpp:105-108`) offsets each
        // surface by (overlap − 0.5·spacing) before the per-component
        // adaptive fill.
        let delta = ((fill.params.overlap - 0.5 * fill.params.spacing) / scale.factor()) as f32;
        let components = crate::geometry::offset_expolygon(
            expolygon,
            delta,
            crate::geometry::JoinType::Miter,
            3.0,
        )
        .map_err(clipper_error)?;
        for component in components {
            polylines.extend(
                filler::fill_surface(
                    &octree,
                    &component,
                    filler::SurfaceGeometry {
                        z: print_z,
                        layer_id,
                        thickness_layers: fill.representative.thickness_layers,
                    },
                    fill.params.spacing,
                    fill.params.multiline,
                    fill.params.anchor_length,
                    fill.params.anchor_length_max,
                    false,
                    scale,
                )
                .map_err(clipper_error)?,
            );
        }
        if polylines.is_empty() {
            continue;
        }
        let polylines = super::join_close_ends::join(
            polylines,
            fill.params.extrusion_role,
            fill.params.spacing,
            (false, true),
            scale,
        );
        let flow = super::materialized_flow(fill.params, fill.params.spacing as f32)?;
        output.collections.push(FillExtrusionCollection {
            entities: polylines
                .into_iter()
                .map(|polyline| {
                    FillExtrusionEntity::Path(FillExtrusionPath {
                        polyline: Polyline3::from_xy(polyline, Vec::new()),
                        z_contoured: false,
                        role: fill.params.extrusion_role,
                        mm3_per_mm: flow.mm3_per_mm,
                        width: flow.width,
                        height: flow.height,
                    })
                })
                .collect(),
            no_sort: false,
        });
    }
    Ok(())
}

/// `PrintObject.cpp:1169-1217` — one per-slice octree per object, spacing,
/// and pattern kind in the centered `PrintObject` frame (`trafo_sliced()`).
/// `FillAdaptive.cpp:314-354` supplies the per-region spacing.
fn octree_for(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    kind: OctreeKind,
    line_spacing: f64,
) -> Result<std::sync::Arc<octree::Octree>, SliceError> {
    if !line_spacing.is_finite() || line_spacing <= 0.0 {
        return Err(SliceError::UnsupportedProjectFeature(
            "sparse_infill_pattern".to_owned(),
        ));
    }
    let key = (object_index, line_spacing.to_bits(), kind);
    // PrintObject.cpp:1169-1257 prepares both AdaptiveCubic and SupportCubic
    // single-body octrees with overhang triangles before anchoring and fill.
    Ok(traversal.adaptive_octrees.get(key))
}

fn centered_transform(
    source: &ProjectObject,
    group: &ResolvedPrintObjectConfig,
    belt_slice: Option<&crate::project_slice::belt::BeltSlice>,
    scale: CoordinateScale,
) -> Result<Transform3d, SliceError> {
    let (transform, center) =
        crate::project_slice::centering::sliced_frame(source, group, belt_slice, scale)?;
    let mut transform = transform.pretranslated(Point3d::new(
        -scale.unscale(center.x()),
        -scale.unscale(center.y()),
        0.0,
    ));
    if let Some(slice) = belt_slice {
        transform = transform.pretranslated(Point3d::new(0.0, 0.0, slice.print_z_offset));
    }
    Ok(transform)
}

fn build_object_octree(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    line_spacing: f64,
    kind: OctreeKind,
    overhang_triangles: &[[f64; 3]],
) -> Result<octree::Octree, SliceError> {
    let (source, group, plan) = object_input(traversal, object_index);
    let transform = centered_transform(source, group, plan.belt_slice.as_ref(), traversal.scale)?;
    Ok(build_in_frame(
        source,
        transform,
        line_spacing,
        kind,
        overhang_triangles,
    ))
}

fn object_input(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> (
    &ProjectObject,
    &ResolvedPrintObjectConfig,
    &crate::project_slice::layers::PlannedPrintObject,
) {
    let prelude = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let identity = prelude.identity();
    let (post_regions, _) = prelude.object.as_parts();
    let (plan, _, _) = post_regions.as_parts();
    // `resolved.objects` is a filtered list (nonprintable groups are
    // dropped by candidates.rs), so look the group up by source index
    // instead of indexing with it.
    // `classic::traversal::finish` already checked this source membership
    // and retained the same resolved list (`PrintObject.cpp:984` ownership).
    let resolved = traversal
        .resolved
        .objects
        .iter()
        .find(|object| object.source_object_index == identity.0)
        .expect("adaptive object retains its resolved source");
    let source = &traversal.project.objects()[identity.0];
    (source, &resolved.print_objects[identity.1], plan)
}

fn build_in_frame(
    source: &ProjectObject,
    object_transform: Transform3d,
    line_spacing: f64,
    kind: OctreeKind,
    overhang_triangles: &[[f64; 3]],
) -> octree::Octree {
    // PrintObject.cpp:1191-1211: transform the mesh with `to_octree * trafo_sliced()`
    // into `Vec3f` vertices for both kinds; overhang triangles already enter from
    // `raw_intersections` in the centered `PrintObject` frame and stay `f64`.
    let mesh = body_mesh::Mesh::rotated(source, object_transform);
    let rotation = octree::octree_rotation_to_octree();
    let overhangs: Vec<[f64; 3]> = overhang_triangles
        .iter()
        .map(|&point| octree::rotate_point(rotation, point))
        .collect();
    octree::build_octree(
        mesh.input(),
        &overhangs,
        line_spacing,
        kind == OctreeKind::Support,
    )
}

fn octree_kind(pattern: crate::project_slice::group_fills::SurfaceFillPattern) -> OctreeKind {
    if matches!(
        pattern,
        crate::project_slice::group_fills::SurfaceFillPattern::Configured(
            crate::ProcessInfillPattern::AdaptiveCubic
        )
    ) {
        OctreeKind::Adaptive
    } else {
        OctreeKind::Support
    }
}

fn clipper_error(error: crate::geometry::ClipperError) -> SliceError {
    SliceError::UnsupportedProjectFeature(format!("sparse_infill_pattern: {error:?}"))
}

/// Sparse anchoring lines (`PrintObject.cpp:2750-2754`: the bridge-over-
/// infill phase generates the sparse infill polylines with the octrees).
pub(in crate::project_slice) fn anchoring_lines(
    adaptive: AdaptiveObject<'_>,
    fill: &SurfaceFill,
    z: f64,
    layer_id: usize,
    scale: CoordinateScale,
) -> Result<Vec<crate::geometry::Polyline>, SliceError> {
    let kind = octree_kind(fill.params.pattern);
    let mut polylines = Vec::new();
    // Fill.cpp:1492-1498 calls Fill::fill_surface (FillBase.cpp:105-117),
    // with the constructor's zero overlap (FillBase.hpp:181-187).
    let delta = ((0.0 - 0.5 * fill.params.spacing) / scale.factor()) as f32;
    for expolygon in &fill.expolygons {
        let octree = adaptive.octree_for_fill(kind, expolygon)?;
        let components = crate::geometry::offset_expolygon(
            expolygon,
            delta,
            crate::geometry::JoinType::Miter,
            3.0,
        )
        .map_err(clipper_error)?;
        for component in components {
            polylines.extend(
                filler::fill_surface(
                    &octree,
                    &component,
                    filler::SurfaceGeometry {
                        z,
                        layer_id,
                        thickness_layers: fill.representative.thickness_layers,
                    },
                    fill.params.spacing,
                    fill.params.multiline,
                    fill.params.anchor_length,
                    fill.params.anchor_length_max,
                    false,
                    scale,
                )
                .map_err(clipper_error)?,
            );
        }
    }
    Ok(polylines)
}
