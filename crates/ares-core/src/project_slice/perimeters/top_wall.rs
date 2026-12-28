//! PerimeterGenerator.cpp:633–656 (v2.5.5): top fill area and over-top length.

use crate::{
    RegionOptions,
    geometry::{
        BoundingBox, CoordinateScale, ExPolygon, JoinType, Polygon, Polyline, intersection_ex,
        intersection_open_polylines, offset_expolygons,
    },
};

const MITER_LIMIT: f64 = 3.0;

pub(super) fn top_fill_replaces_inner_walls(region: &RegionOptions) -> bool {
    region.top_shell_layers.0 > 0
        && region.top_surface_density.0 > 0.0
        && region.top_surface_expansion.0 > 0.0
}

pub(super) fn top_fill_area(
    top_fills: &[ExPolygon],
    fill_clip: &[ExPolygon],
    ext_perimeter_spacing: i64,
) -> Result<Vec<ExPolygon>, crate::geometry::ClipperError> {
    let grown = offset_expolygons(
        top_fills,
        (ext_perimeter_spacing / 2) as f32,
        JoinType::Miter,
        MITER_LIMIT,
    )?;
    intersection_ex(fill_clip, &grown)
}

pub(super) struct TopRegion<'a> {
    polygons: &'a [ExPolygon],
    bounds: Option<BoundingBox>,
}

impl<'a> TopRegion<'a> {
    pub(super) fn new(polygons: &'a [ExPolygon], scale: CoordinateScale) -> Self {
        let bounds = BoundingBox::from_expolygons(polygons)
            .map(|bounds| bounds.inflated(scale.scaled_delta(1e-4).round() as i64));
        Self { polygons, bounds }
    }

    pub(super) fn over_length(
        &self,
        centerline: &Polyline,
    ) -> Result<f64, crate::geometry::ClipperError> {
        let Some(bounds) = self.bounds else {
            return Ok(0.0);
        };
        let Some(line_bounds) = BoundingBox::from_points(centerline.points().iter().copied())
        else {
            return Ok(0.0);
        };
        if !line_bounds.overlap(bounds) {
            return Ok(0.0);
        }
        let clip = self
            .polygons
            .iter()
            .flat_map(|polygon| std::iter::once(polygon.contour()).chain(polygon.holes()))
            .cloned()
            .collect::<Vec<Polygon>>();
        Ok(
            intersection_open_polylines(std::slice::from_ref(centerline), &clip)?
                .iter()
                .map(Polyline::length)
                .sum(),
        )
    }
}
