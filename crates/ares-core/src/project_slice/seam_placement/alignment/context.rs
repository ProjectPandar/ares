#[cfg(test)]
mod tests;
mod unsupported;
use crate::geometry::{CoordinateScale, ExPolygon, Point, Polygon};
use crate::project_slice::layers::PlannedLayer;

use super::LayerPlan;

pub(super) struct LayerPopulationInput<'a> {
    pub(super) compute_embedding: bool,
    pub(super) layer_slices: &'a [Vec<ExPolygon>],
    pub(super) planned_layers: &'a [PlannedLayer],
    pub(super) scale: CoordinateScale,
}

pub(super) fn populate_layer(
    current: &mut LayerPlan,
    layer_index: usize,
    input: LayerPopulationInput<'_>,
) {
    let LayerPopulationInput {
        compute_embedding,
        layer_slices,
        planned_layers,
        scale,
    } = input;
    if compute_embedding {
        populate_embedded_distance(current, &layer_slices[layer_index], scale);
    }
    if layer_index > 0 {
        unsupported::populate_previous_layer_distances(
            &layer_slices[layer_index - 1],
            current,
            planned_layers[layer_index].height,
            scale,
        );
    }
}

#[derive(Clone, Copy)]
struct IntBox {
    min_x: i64,
    min_y: i64,
    max_x: i64,
    max_y: i64,
}

impl IntBox {
    fn from_polygon(polygon: &Polygon) -> Option<Self> {
        let first = polygon.points().first()?;
        let mut b = Self {
            min_x: first.x(),
            min_y: first.y(),
            max_x: first.x(),
            max_y: first.y(),
        };
        for p in &polygon.points()[1..] {
            b.min_x = b.min_x.min(p.x());
            b.min_y = b.min_y.min(p.y());
            b.max_x = b.max_x.max(p.x());
            b.max_y = b.max_y.max(p.y());
        }
        Some(b)
    }

    #[inline]
    fn contains(self, point: Point) -> bool {
        point.x() >= self.min_x
            && point.x() <= self.max_x
            && point.y() >= self.min_y
            && point.y() <= self.max_y
    }
}

struct SliceBoxes {
    contour: Option<IntBox>,
    holes: Vec<Option<IntBox>>,
}

#[derive(Clone, Copy)]
struct FloatSeg {
    start: (f32, f32),
    end: (f32, f32),
}

struct SliceDistanceIndex<'a> {
    slices: &'a [ExPolygon],
    boxes: Vec<SliceBoxes>,
    segments: Vec<FloatSeg>,
}

impl<'a> SliceDistanceIndex<'a> {
    fn new(slices: &'a [ExPolygon], scale: CoordinateScale) -> Self {
        let mut boxes = Vec::with_capacity(slices.len());
        let mut segments = Vec::new();
        for slice in slices {
            boxes.push(SliceBoxes {
                contour: IntBox::from_polygon(slice.contour()),
                holes: slice.holes().iter().map(IntBox::from_polygon).collect(),
            });
            for polygon in std::iter::once(slice.contour()).chain(slice.holes()) {
                collect_polygon_segments(polygon, scale, &mut segments);
            }
        }
        Self {
            slices,
            boxes,
            segments,
        }
    }

    fn signed_distance(&self, point: (f32, f32), scale: CoordinateScale) -> f32 {
        let scaled = Point::new(
            scale
                .checked_scale(f64::from(point.0))
                .expect("candidate X is scalable"),
            scale
                .checked_scale(f64::from(point.1))
                .expect("candidate Y is scalable"),
        );
        let inside = self.slices.iter().zip(&self.boxes).any(|(slice, sbox)| {
            sbox.contour.is_some_and(|b| b.contains(scaled))
                && slice.contour().contains(&scaled)
                && !slice.holes().iter().zip(&sbox.holes).any(|(hole, hbox)| {
                    hbox.is_some_and(|b| b.contains(scaled)) && hole.contains(&scaled)
                })
        });
        // A box lower bound computed in f32 can round above the computed
        // `point_segment_distance` of a segment in the box (and platform `hypot`
        // rounding differs), so no prune is provably exact. Scanning every
        // segment and reducing with `f32::min` returns the brute-force minimum
        // on every input and platform.
        let distance = self
            .segments
            .iter()
            .map(|seg| point_segment_distance(point, seg.start, seg.end))
            .reduce(f32::min)
            .unwrap_or(f32::INFINITY);
        if inside { -distance } else { distance }
    }
}

fn collect_polygon_segments(polygon: &Polygon, scale: CoordinateScale, out: &mut Vec<FloatSeg>) {
    let pts = polygon.points();
    if pts.is_empty() {
        return;
    }
    for i in 0..pts.len() {
        let s = pts[i];
        let e = pts[(i + 1) % pts.len()];
        out.push(FloatSeg {
            start: (scale.unscale(s.x()) as f32, scale.unscale(s.y()) as f32),
            end: (scale.unscale(e.x()) as f32, scale.unscale(e.y()) as f32),
        });
    }
}

fn populate_embedded_distance(
    layer: &mut LayerPlan,
    layer_slices: &[ExPolygon],
    scale: CoordinateScale,
) {
    if layer.candidates.points.is_empty() {
        return;
    }
    let index = SliceDistanceIndex::new(layer_slices, scale);
    for candidate_index in 0..layer.candidates.points.len() {
        let distance = index.signed_distance(position(layer, candidate_index), scale);
        layer.embedded_distances[candidate_index] =
            distance + 0.65 * flow_width(layer, candidate_index);
    }
}

fn flow_width(layer: &LayerPlan, candidate_index: usize) -> f32 {
    let perimeter = layer.candidates.points[candidate_index].perimeter_index;
    layer.candidates.perimeters[perimeter].flow_width
}

fn position(layer: &LayerPlan, candidate_index: usize) -> (f32, f32) {
    let position = layer.candidates.points[candidate_index].position;
    (position.x, position.y)
}

fn point_segment_distance(point: (f32, f32), start: (f32, f32), end: (f32, f32)) -> f32 {
    let edge = (end.0 - start.0, end.1 - start.1);
    let length_squared = edge.0.mul_add(edge.0, edge.1 * edge.1);
    if length_squared == 0.0 {
        return (point.0 - start.0).hypot(point.1 - start.1);
    }
    let projection = (((point.0 - start.0) * edge.0 + (point.1 - start.1) * edge.1)
        / length_squared)
        .clamp(0.0, 1.0);
    let closest = (start.0 + projection * edge.0, start.1 + projection * edge.1);
    (point.0 - closest.0).hypot(point.1 - closest.1)
}
