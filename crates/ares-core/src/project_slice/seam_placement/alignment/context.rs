mod unsupported;
use crate::geometry::{CoordinateScale, ExPolygon, Line, LineDistanceTree, Point, Polygon};
use crate::project_slice::layers::PlannedLayer;
use crate::{CancelToken, SliceError};

use super::LayerPlan;

pub(super) struct PopulationInput<'a> {
    pub(super) compute_embedding: &'a [bool],
    pub(super) layer_slices: &'a [Vec<ExPolygon>],
    pub(super) planned_layers: &'a [PlannedLayer],
    pub(super) scale: CoordinateScale,
    pub(super) cancel: &'a CancelToken,
}

pub(super) fn populate(
    layers: &mut [LayerPlan],
    input: PopulationInput<'_>,
) -> Result<(), SliceError> {
    let PopulationInput {
        compute_embedding,
        layer_slices,
        planned_layers,
        scale,
        cancel,
    } = input;
    assert_eq!(layers.len(), compute_embedding.len());
    assert_eq!(layers.len(), layer_slices.len());
    // SeamPlacer.cpp:1683-1734 embeds layer context; its independent loop is :1688.
    crate::parallel::par_for_each_mut_try(layers, cancel, |layer_index, current| {
        if compute_embedding[layer_index] {
            populate_embedded_distance(current, &layer_slices[layer_index], scale);
        }
        if layer_index > 0 {
            unsupported::populate(&layer_slices[layer_index - 1], current, scale);
            populate_overhang(
                &layer_slices[layer_index - 1],
                current,
                planned_layers[layer_index].height,
                scale,
            );
        }
        Ok(())
    })
}

fn populate_overhang(
    previous_slices: &[ExPolygon],
    current: &mut LayerPlan,
    layer_height: f64,
    scale: CoordinateScale,
) {
    // ExPolygon.hpp:175-192 / Line.hpp:251: Linef endpoints and queries are double.
    let lines: Vec<_> = previous_slices
        .iter()
        .flat_map(|slice| std::iter::once(slice.contour()).chain(slice.holes()))
        .flat_map(|polygon| {
            let points = polygon.points();
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .take(points.len())
                .map(|(&a, &b)| Line::new(a, b))
        })
        .collect();
    let tree = LineDistanceTree::new(&lines);
    // SeamPlacer.hpp:122 uses a float angle; tan(float) rounds before
    // multiplication by Layer::height (double).
    let threshold = 45.0_f32 * std::f32::consts::PI / 180.0;
    let threshold_tangent = f64::from(f64::from(threshold).tan() as f32);
    for index in 0..current.candidates.points.len() {
        let point = position(current, index);
        let flow_width = flow_width(current, index);
        let query = [f64::from(point.0), f64::from(point.1)];
        let distance = tree
            .nearest_mm(query, scale.factor())
            .map_or(f64::INFINITY, |hit| {
                hit.squared_distance.sqrt() * f64::from(tree.outside_mm(query, scale.factor()))
            });
        let overhang =
            (distance + f64::from(0.65_f32 * flow_width) - threshold_tangent * layer_height) as f32;
        current.overhangs[index] = overhang.max(0.0);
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
    bounds: [f32; 4],
}

#[derive(Clone, Copy)]
struct SegNode {
    bounds: [f32; 4],
    offset: u32,
    count: u32,
}

struct SliceDistanceIndex<'a> {
    slices: &'a [ExPolygon],
    boxes: Vec<SliceBoxes>,
    nodes: Vec<SegNode>,
    segments: Vec<FloatSeg>,
}

impl<'a> SliceDistanceIndex<'a> {
    fn new(slices: &'a [ExPolygon], scale: CoordinateScale) -> Self {
        let mut boxes = Vec::with_capacity(slices.len());
        let mut raw_segments = Vec::new();
        for slice in slices {
            boxes.push(SliceBoxes {
                contour: IntBox::from_polygon(slice.contour()),
                holes: slice.holes().iter().map(IntBox::from_polygon).collect(),
            });
            for polygon in std::iter::once(slice.contour()).chain(slice.holes()) {
                collect_polygon_segments(polygon, scale, &mut raw_segments);
            }
        }
        let mut nodes = Vec::with_capacity(raw_segments.len());
        let mut segments = Vec::with_capacity(raw_segments.len());
        if !raw_segments.is_empty() {
            build_seg_bvh(&mut nodes, &mut segments, &mut raw_segments);
        }
        Self {
            slices,
            boxes,
            nodes,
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
        let distance = if self.nodes.is_empty() {
            f32::INFINITY
        } else {
            let mut best = f32::INFINITY;
            query_seg_bvh(&self.nodes, &self.segments, 0, point, &mut best);
            best
        };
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
        let start = (scale.unscale(s.x()) as f32, scale.unscale(s.y()) as f32);
        let end = (scale.unscale(e.x()) as f32, scale.unscale(e.y()) as f32);
        out.push(FloatSeg {
            start,
            end,
            bounds: [
                start.0.min(end.0),
                start.1.min(end.1),
                start.0.max(end.0),
                start.1.max(end.1),
            ],
        });
    }
}

fn union_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn build_seg_bvh(nodes: &mut Vec<SegNode>, out: &mut Vec<FloatSeg>, slice: &mut [FloatSeg]) {
    let bounds = slice[1..]
        .iter()
        .fold(slice[0].bounds, |acc, s| union_bounds(acc, s.bounds));
    if slice.len() <= 4 {
        let offset = out.len() as u32;
        out.extend_from_slice(slice);
        nodes.push(SegNode {
            bounds,
            offset,
            count: slice.len() as u32,
        });
        return;
    }
    let axis = usize::from((bounds[3] - bounds[1]) > (bounds[2] - bounds[0]));
    let mid = slice.len() / 2;
    slice.select_nth_unstable_by(mid, |a, b| {
        let ca = if axis == 0 {
            a.start.0 + a.end.0
        } else {
            a.start.1 + a.end.1
        };
        let cb = if axis == 0 {
            b.start.0 + b.end.0
        } else {
            b.start.1 + b.end.1
        };
        ca.total_cmp(&cb)
    });
    let idx = nodes.len();
    nodes.push(SegNode {
        bounds,
        offset: 0,
        count: 0,
    });
    let (left, right) = slice.split_at_mut(mid);
    build_seg_bvh(nodes, out, left);
    nodes[idx].offset = nodes.len() as u32;
    build_seg_bvh(nodes, out, right);
}

#[inline]
fn box_lower_dist(bounds: [f32; 4], point: (f32, f32)) -> f32 {
    let dx = (bounds[0] - point.0).max(point.0 - bounds[2]).max(0.0);
    let dy = (bounds[1] - point.1).max(point.1 - bounds[3]).max(0.0);
    dx.hypot(dy)
}

#[inline]
fn can_improve(lower: f32, best: f32) -> bool {
    !best.is_finite() || lower <= best * (1.0 + 4.0 * f32::EPSILON) + 1e-6
}

fn query_seg_bvh(
    nodes: &[SegNode],
    segments: &[FloatSeg],
    node_idx: usize,
    point: (f32, f32),
    best: &mut f32,
) {
    let node = nodes[node_idx];
    if node.count > 0 {
        let start = node.offset as usize;
        for seg in &segments[start..start + node.count as usize] {
            let d = point_segment_distance(point, seg.start, seg.end);
            if d < *best {
                *best = d;
            }
        }
        return;
    }
    let left = node_idx + 1;
    let right = node.offset as usize;
    let dl = box_lower_dist(nodes[left].bounds, point);
    let dr = box_lower_dist(nodes[right].bounds, point);
    let (first, d_first, second, d_second) = if dl <= dr {
        (left, dl, right, dr)
    } else {
        (right, dr, left, dl)
    };
    if can_improve(d_first, *best) {
        query_seg_bvh(nodes, segments, first, point, best);
    }
    if can_improve(d_second, *best) {
        query_seg_bvh(nodes, segments, second, point, best);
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
