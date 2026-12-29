//! `GLGizmoPainterBase::get_projected_mouse_positions` (v2.5.5 `GLGizmoPainterBase.cpp:547-660`):
//! grouping sampled ray hits by part, Douglas-Peucker simplification in the hit plane and capsule segments.

use super::paint::PaintSample;
use crate::{Project, SliceError};

const EPSILON: f64 = 1e-4;
const SCALE: f64 = 1_000_000.0;

pub(super) struct Segment {
    pub(super) volume: u32,
    pub(super) triangle: usize,
    pub(super) hit: [f32; 3],
    pub(super) previous: Option<(usize, [f32; 3])>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt();
    if len > 0.0 {
        [a[0] / len, a[1] / len, a[2] / len]
    } else {
        a
    }
}

struct Plane {
    origin: [f64; 3],
    first: [f64; 3],
    second: [f64; 3],
}

fn find_plane(points: &[[f64; 3]]) -> Option<Plane> {
    for index in 2..points.len() {
        let first_point = points[index - 2];
        let second_point = points[index - 1];
        let third_point = points[index];
        let first = sub(first_point, second_point);
        let second = sub(third_point, second_point);
        if dot(cross(first, second), cross(first, second)) > EPSILON * EPSILON {
            let first_n = normalize(first);
            let factor = dot(first, second) / dot(first, first);
            let second_n = normalize(sub(
                second,
                [first[0] * factor, first[1] * factor, first[2] * factor],
            ));
            return Some(Plane {
                origin: second_point,
                first: first_n,
                second: second_n,
            });
        }
    }
    None
}

fn line_distance_sq(point: [i64; 2], a: [i64; 2], b: [i64; 2]) -> f64 {
    let v = [(b[0] - a[0]) as f64, (b[1] - a[1]) as f64];
    let va = [(point[0] - a[0]) as f64, (point[1] - a[1]) as f64];
    let l2 = v[0] * v[0] + v[1] * v[1];
    if l2 == 0.0 {
        return va[0] * va[0] + va[1] * va[1];
    }
    let t = (va[0] * v[0] + va[1] * v[1]) / l2;
    if t <= 0.0 {
        return va[0] * va[0] + va[1] * va[1];
    }
    if t >= 1.0 {
        let bx = point[0] as f64 - b[0] as f64;
        let by = point[1] as f64 - b[1] as f64;
        return bx * bx + by * by;
    }
    let dx = t * v[0] - va[0];
    let dy = t * v[1] - va[1];
    dx * dx + dy * dy
}

fn furthest_point(points: &[[i64; 2]], anchor: usize, floater: usize) -> (f64, usize) {
    let mut max_dist_sq = 0.0;
    let mut furthest = anchor;
    for index in anchor + 1..floater {
        let dist_sq = line_distance_sq(points[index], points[anchor], points[floater]);
        if dist_sq > max_dist_sq {
            max_dist_sq = dist_sq;
            furthest = index;
        }
    }
    (max_dist_sq, furthest)
}

/// `MultiPoint::_douglas_peucker` (`MultiPoint.cpp:175-240`), on scaled integer plane coordinates.
fn douglas_peucker(points: Vec<[i64; 2]>, tolerance: f64) -> Vec<[i64; 2]> {
    if points.is_empty() {
        return points;
    }
    let tolerance_sq = tolerance * tolerance;
    let mut result = vec![points[0]];
    let mut anchor_idx = 0usize;
    let mut floater_idx = points.len() - 1;
    if anchor_idx == floater_idx {
        return result;
    }
    let mut stack = vec![floater_idx];
    loop {
        let (max_dist_sq, furthest) = furthest_point(&points, anchor_idx, floater_idx);
        if max_dist_sq > tolerance_sq {
            floater_idx = furthest;
            stack.push(furthest);
            continue;
        }
        result.push(points[floater_idx]);
        anchor_idx = floater_idx;
        stack.pop();
        let Some(&next) = stack.last() else { break };
        floater_idx = next;
    }
    result
}

fn point_triangle_distance_sq(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    // Ericson, Real-Time Collision Detection: closest point on triangle.
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let closest = [a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]];
        return dot(sub(p, closest), sub(p, closest));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let closest = [a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]];
        return dot(sub(p, closest), sub(p, closest));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        let closest = [b[0] + w * bc[0], b[1] + w * bc[1], b[2] + w * bc[2]];
        return dot(sub(p, closest), sub(p, closest));
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let closest = [
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ];
    dot(sub(p, closest), sub(p, closest))
}

fn closest_facet(vertices: &[crate::Point3d], triangles: &[[u32; 3]], point: [f32; 3]) -> usize {
    let p = point.map(f64::from);
    let vertex = |index: u32| {
        let v = vertices[index as usize];
        [v.x, v.y, v.z]
    };
    let mut best = 0usize;
    let mut best_dist = f64::INFINITY;
    for (index, &[a, b, c]) in triangles.iter().enumerate() {
        let a = vertex(a);
        let b = vertex(b);
        let c = vertex(c);
        let dist = point_triangle_distance_sq(p, a, b, c);
        if dist < best_dist {
            best_dist = dist;
            best = index;
        }
    }
    best
}

fn process_group(
    vertices: &[crate::Point3d],
    triangles: &[[u32; 3]],
    samples: &[&PaintSample],
    radius: f32,
) -> Vec<([f32; 3], usize)> {
    let points: Vec<[f64; 3]> = samples
        .iter()
        .map(|sample| sample.hit.map(f64::from))
        .collect();
    let simplified: Vec<([f32; 3], usize)> = if samples.len() <= 2 {
        samples
            .iter()
            .map(|sample| (sample.hit, sample.triangle))
            .collect()
    } else if samples
        .iter()
        .all(|sample| sample.triangle == samples[0].triangle)
    {
        let first = samples[0];
        let last = samples[samples.len() - 1];
        vec![(first.hit, first.triangle), (last.hit, last.triangle)]
    } else if let Some(plane) = find_plane(&points) {
        let scaled: Vec<[i64; 2]> = points
            .iter()
            .map(|point| {
                let diff = sub(*point, plane.origin);
                [
                    (dot(plane.first, diff) * SCALE).round() as i64,
                    (dot(plane.second, diff) * SCALE).round() as i64,
                ]
            })
            .collect();
        let simplified = douglas_peucker(scaled, f64::from(radius) * SCALE / 10.0);
        simplified
            .into_iter()
            .map(|point| {
                let x = point[0] as f64 / SCALE;
                let y = point[1] as f64 / SCALE;
                let new_point = [
                    (plane.origin[0] + x * plane.first[0] + y * plane.second[0]) as f32,
                    (plane.origin[1] + x * plane.first[1] + y * plane.second[1]) as f32,
                    (plane.origin[2] + x * plane.first[2] + y * plane.second[2]) as f32,
                ];
                (new_point, closest_facet(vertices, triangles, new_point))
            })
            .collect()
    } else {
        let first = samples[0];
        let last = samples[samples.len() - 1];
        vec![(first.hit, first.triangle), (last.hit, last.triangle)]
    };
    simplified
}

pub(super) fn project_samples(
    project: &Project,
    object: u32,
    instance: usize,
    samples: &[PaintSample],
    radius: f32,
) -> Result<Vec<Segment>, SliceError> {
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    let object = project
        .objects()
        .iter()
        .find(|candidate| candidate.id() == object)
        .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
    if instance >= object.instances().len() {
        return Err(SliceError::InvalidInput("No such instance".into()));
    }
    let mut segments = Vec::new();
    let mut start = 0usize;
    while start < samples.len() {
        let volume = samples[start].volume;
        let mut end = start + 1;
        while end < samples.len() && samples[end].volume == volume {
            end += 1;
        }
        let part = object
            .volumes()
            .iter()
            .find(|part| {
                part.id() == volume && part.volume_type() == crate::ProjectVolumeType::ModelPart
            })
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let mesh = part.mesh();
        let group: Vec<&PaintSample> = samples[start..end].iter().collect();
        let points = process_group(mesh.vertices(), mesh.triangles(), &group, radius);
        if points.len() == 1 {
            segments.push(Segment {
                volume,
                triangle: points[0].1,
                hit: points[0].0,
                previous: None,
            });
        } else {
            for pair in points.windows(2) {
                segments.push(Segment {
                    volume,
                    triangle: pair[1].1,
                    hit: pair[1].0,
                    previous: Some((pair[0].1, pair[0].0)),
                });
            }
        }
        start = end;
    }
    Ok(segments)
}
