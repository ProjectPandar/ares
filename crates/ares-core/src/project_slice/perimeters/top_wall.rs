//! PerimeterGenerator.cpp:637–672. Both wall generators classify vertices before clipping.

use crate::{
    RegionOptions,
    geometry::{BoundingBox, CoordinateScale, ExPolygon, Point, point_in_polygon},
};

pub(super) fn top_fill_replaces_inner_walls(region: &RegionOptions) -> bool {
    region.top_shell_layers.0 > 0
        && region.top_surface_density.0 > 0.0
        && region.top_surface_expansion.0 > 0.0
}

pub(super) enum TopOverlap {
    None,
    Partial,
    Full,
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

    pub(super) fn classify(&self, points: impl ExactSizeIterator<Item = Point>) -> TopOverlap {
        let count = points.len();
        let inside = points.filter(|&p| self.contains(p)).count();
        match inside {
            0 => TopOverlap::None,
            n if n == count => TopOverlap::Full,
            _ => TopOverlap::Partial,
        }
    }

    fn contains(&self, point: Point) -> bool {
        self.bounds.is_some_and(|bounds| bounds.contains(point))
            && self.polygons.iter().any(|p| {
                point_in_polygon(point, p.contour().points()) == 1
                    && !p.holes().iter().any(|hole| hole.contains(&point))
            })
    }
}
