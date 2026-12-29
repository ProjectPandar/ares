//! OrcaSlicer 2.5.0 scarf constructor splits in `ExtrusionEntity.cpp`.

use super::{ExtrusionPath, Point3, lerp};
use crate::project_slice::perimeters::classic::materialize::{FittedMove, Polyline3};

pub(super) fn path(
    src: &ExtrusionPath,
    (distance, snap): (f64, f64),
    scale: f64,
) -> (ExtrusionPath, ExtrusionPath) {
    let points = &src.polyline.points;
    let epsilon = 0.0001 / scale;
    let mut traversed = 0.0;
    for (index, segment) in points.windows(2).enumerate() {
        let length = segment_length(segment);
        let end_length = traversed + length;
        if end_length < distance {
            traversed = end_length;
            continue;
        }
        let exact = lerp(segment[0], segment[1], (distance - traversed) / length);
        let remainder = end_length - distance;
        let short_remainder = remainder < snap;
        let skip_vertex = short_remainder
            && distance >= epsilon
            && index + 2 < points.len()
            && chord_distance(exact, points[index + 2], segment[1]) <= 0.05 / scale;
        let snapped = short_remainder && !skip_vertex;
        if src.polyline.fitting.is_empty() {
            let (before, after) = unfitted(
                points,
                index,
                if snapped { segment[1] } else { exact },
                skip_vertex,
            );
            return (copy_with_points(src, before), copy_with_points(src, after));
        }

        // `Polyline3::split_at_length` uses the stored vertex before trying
        // to join a cut inside an edge. The snap branch bypasses that search.
        let vertex = if snapped {
            Some(index + 1)
        } else if distance < epsilon {
            Some(0)
        } else if remainder < epsilon
            && points[index + 1..]
                .windows(2)
                .fold(end_length, |total, edge| total + segment_length(edge))
                - distance
                < epsilon
        {
            Some(points.len() - 1)
        } else {
            points.iter().position(|&point| point == exact)
        };
        let (before, after) = fitted(&src.polyline, (index, exact, vertex), skip_vertex, scale);
        return (
            copy_with_points(src, before),
            copy_with_polyline(src, after),
        );
    }
    (
        src.clone(),
        copy_with_points(src, vec![*points.last().unwrap()]),
    )
}

// `ExtrusionEntity.cpp:569-583`, `Polyline.cpp:901-945`: retain only the
// prefix of the detailed, unfitted path; the later additive clip is separate.
pub(super) fn complementary_prefix(
    points: &mut Vec<Point3>,
    seam_gap: f64,
    scale: f64,
) -> Option<f64> {
    let length: f64 = points.windows(2).map(segment_length).sum();
    if length <= seam_gap {
        return None;
    }
    let distance = length - seam_gap;
    let fraction = distance / length;
    let epsilon = 0.0001 / scale;
    if distance < epsilon {
        points.truncate(1);
        return Some(fraction);
    }
    if length - distance < epsilon {
        return Some(fraction);
    }

    let mut traversed = 0.0;
    for (index, segment) in points.windows(2).enumerate() {
        let edge_length = segment_length(segment);
        let next = traversed + edge_length;
        if next < distance {
            traversed = next;
            continue;
        }
        let cut = lerp(segment[0], segment[1], (distance - traversed) / edge_length);
        if let Some(vertex) = points.iter().position(|&point| point == cut) {
            points.truncate(vertex + 1);
        } else {
            points.truncate(index + 1);
            points.push(cut);
        }
        break;
    }
    Some(fraction)
}

fn unfitted(
    points: &[Point3],
    index: usize,
    cut: Point3,
    skip: bool,
) -> (Vec<Point3>, Vec<Point3>) {
    let mut before = points[..=index].to_vec();
    if before.last() != Some(&cut) {
        before.push(cut);
    }
    let tail = index + 1 + usize::from(skip);
    let mut after = Vec::with_capacity(points.len() - tail + 1);
    if skip || cut != points[index + 1] {
        after.push(cut);
    }
    after.extend_from_slice(&points[tail..]);
    (before, after)
}

// `Polyline.cpp:766-790,901-1013`: split at the vertices adjacent to a cut
// inside an edge, then connect their fitted endpoints to the cut by lines.
fn fitted(
    src: &Polyline3,
    (edge, exact, vertex): (usize, Point3, Option<usize>),
    skip_vertex: bool,
    scale: f64,
) -> (Vec<Point3>, Polyline3) {
    let last = vertex.unwrap_or(edge);
    let first = if skip_vertex {
        edge + 2
    } else {
        vertex.unwrap_or(edge + 1)
    };
    let mut ramp = src.points[..=last].to_vec();
    // The ramp is subdivided as lines. Only the clipped endpoint, not the
    // prefix fitting spans, survives subdivision.
    if let Some(mut span) = src
        .fitting
        .iter()
        .copied()
        .find(|span| span.start < last && last < span.end)
    {
        ramp[last] = clip_arc_endpoint(&mut span, &src.points, last, false, scale);
    }
    if vertex.is_none() && ramp[last] != exact {
        ramp.push(exact);
    }

    let mut flat = Polyline3 {
        points: src.points[first..].to_vec(),
        fitting: Vec::new(),
    };
    for mut span in src.fitting.iter().copied().filter(|span| span.end > first) {
        if span.start < first {
            flat.points[0] = clip_arc_endpoint(&mut span, &src.points, first, true, scale);
            span.start = first;
        }
        span.start -= first;
        span.end -= first;
        flat.fitting.push(span);
    }
    if skip_vertex || vertex.is_none() {
        prepend_join(&mut flat, *ramp.last().unwrap());
    }
    (ramp, flat)
}

// `Polyline.cpp:836-850,1015-1027`: prepend a line without refitting the flat.
fn prepend_join(flat: &mut Polyline3, cut: Point3) {
    if flat.points[0] == cut {
        return;
    }
    flat.points.insert(0, cut);
    for span in &mut flat.fitting {
        span.start += 1;
        span.end += 1;
    }
    if let Some(first) = flat.fitting.first_mut() {
        if first.arc.is_none() {
            first.start = 0;
        } else {
            flat.fitting.insert(
                0,
                FittedMove {
                    start: 0,
                    end: 1,
                    arc: None,
                },
            );
        }
    }
}

// `Circle.cpp:225-241,253-281`: clip only inside the directed arc and use the
// circle's closest point in scaled coordinates; an invalid cut becomes linear.
fn clip_arc_endpoint(
    span: &mut FittedMove,
    points: &[Point3],
    cut: usize,
    clip_start: bool,
    scale: f64,
) -> Point3 {
    let point = points[cut];
    let Some(mut arc) = span.arc else {
        return point;
    };
    let center = (
        (arc.center.0 / scale).round() as i64,
        (arc.center.1 / scale).round() as i64,
    );
    let relative = |point: Point3| ((point.x - center.0) as f64, (point.y - center.1) as f64);
    let polar = |point| {
        let (x, y) = relative(point);
        let theta = y.atan2(x);
        if theta < 0.0 {
            theta + std::f64::consts::TAU
        } else {
            theta
        }
    };
    let sweep = |from, to| {
        let delta = if arc.clockwise { from - to } else { to - from };
        if delta < 0.0 {
            delta + std::f64::consts::TAU
        } else {
            delta
        }
    };
    let start = polar(points[span.start]);
    let end = polar(points[span.end]);
    let offset = sweep(start, polar(point));
    let (x, y) = relative(point);
    if (x == 0.0 && y == 0.0) || offset <= 0.0 || offset >= sweep(start, end) {
        span.arc = None;
        return point;
    }
    let norm = (x * x + y * y).sqrt();
    let radius = arc.radius / scale;
    let projected = Point3 {
        x: center.0 + (x / norm * radius) as i64,
        y: center.1 + (y / norm * radius) as i64,
        z: 0,
    };
    let angle = polar(projected);
    let clipped_sweep = if clip_start {
        sweep(angle, end)
    } else {
        sweep(start, angle)
    };
    arc.length = clipped_sweep * radius * scale;
    span.arc = Some(arc);
    projected
}

fn segment_length(segment: &[Point3]) -> f64 {
    let delta = difference(segment[1], segment[0]);
    dot(delta, delta).sqrt()
}

fn chord_distance(a: Point3, b: Point3, p: Point3) -> f64 {
    let chord = difference(b, a);
    let offset = difference(p, a);
    let squared_length = dot(chord, chord);
    let t = if squared_length > 0.0 {
        (dot(offset, chord) / squared_length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let deviation = std::array::from_fn(|i| offset[i] - t * chord[i]);
    dot(deviation, deviation).sqrt()
}

fn difference(a: Point3, b: Point3) -> [f64; 3] {
    [
        a.x as f64 - b.x as f64,
        a.y as f64 - b.y as f64,
        a.z as f64 - b.z as f64,
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn copy_with_points(path: &ExtrusionPath, points: Vec<Point3>) -> ExtrusionPath {
    copy_with_polyline(
        path,
        Polyline3 {
            points,
            fitting: Vec::new(),
        },
    )
}

fn copy_with_polyline(path: &ExtrusionPath, polyline: Polyline3) -> ExtrusionPath {
    ExtrusionPath {
        z_kind: path.z_kind,
        polyline,
        role: path.role,
        can_reverse: path.can_reverse,
        mm3_per_mm: path.mm3_per_mm,
        width: path.width,
        height: path.height,
        inset_idx: path.inset_idx,
    }
}
