//! SeamPlacer.cpp:739–961, paint samples and central enforcer.

use crate::{
    SliceError,
    project_slice::seam_candidates::{
        ExactPaintEnds, PaintState, SeamCandidate, SeamCandidatePosition,
    },
};

use super::{
    SeamPaint, Vec3,
    intervals::{ArcLoop, Interval, TOLERANCE, includes},
};

pub(in crate::project_slice::seam_placement) const OVERSAMPLING: f32 = 0.2;

pub(in crate::project_slice) fn paint_candidates(
    paint: &SeamPaint,
    vertices: Vec<SeamCandidate>,
    xy: &[[f64; 2]],
    width: f32,
    normalize_full_paint: bool,
) -> Result<(Vec<SeamCandidate>, ExactPaintEnds), SliceError> {
    let loop_arc = ArcLoop::new(xy, vertices[0].position.z);
    let length = loop_arc.length();
    let green = loop_arc.intervals(width, &paint.enforcers.contour);
    let red = loop_arc.intervals(width, &paint.blockers.contour);
    // SeamPlacer.cpp:754-755: ignore_full_paint also requires
    // !inserted_seam_position && weak_segments.empty(); the caller
    // (process_polygon) passes exactly those terms as
    // `normalize_full_paint`, so a loop carrying a precise point or
    // weak segments keeps ordinary paint typing.
    let ignore_full_paint = normalize_full_paint
        && green.is_empty()
        && fully_enforced_loop(xy, vertices[0].position.z, width, paint);
    let ends = ExactPaintEnds {
        enforced: !green.is_empty(),
        blocked: !red.is_empty(),
    };
    let mut marks = interval_marks(&green, &red, length);
    // SeamPlacer.cpp:777,810-819: legacy green oversampling is skipped when
    // the full paint is ignored.
    if !ignore_full_paint && !red.is_empty() && green.is_empty() {
        for i in 0..vertices.len() {
            let edge = loop_arc.arc[i + 1] - loop_arc.arc[i];
            oversample(
                paint,
                loop_arc.point_at(loop_arc.arc[i]),
                edge as f32,
                |s| {
                    marks.push(loop_arc.arc[i] + f64::from(s));
                },
            );
        }
    }
    marks.iter_mut().for_each(|at| *at %= length);
    marks.sort_unstable_by(f64::total_cmp);
    let mut kept = 0;
    for i in 0..marks.len() {
        if kept == 0 || marks[i] - marks[kept - 1] >= TOLERANCE {
            marks[kept] = marks[i];
            kept += 1;
        }
    }
    marks.truncate(kept);

    let classify = |point, at| {
        if includes(&red, at, length) && paint.blockers.near(point, width) {
            PaintState::Blocked
        } else if !ignore_full_paint
            && includes(&green, at, length)
            && paint.enforcers.near(point, width)
        {
            PaintState::Enforced
        } else {
            PaintState::Neutral
        }
    };
    let perimeter_index = vertices[0].perimeter_index;
    let mut points = Vec::with_capacity(vertices.len() + marks.len());
    let inserted = |point: Vec3, at| SeamCandidate {
        position: SeamCandidatePosition {
            x: point.x,
            y: point.y,
            z: point.z,
        },
        perimeter_index,
        local_ccw_angle: 0.0,
        paint: classify(point, at),
        central_enforcer: false,
    };
    for (i, vertex) in vertices.iter().enumerate() {
        let start = as_vec(vertex.position);
        let at = loop_arc.arc[i];
        let end = loop_arc.arc[i + 1];
        points.push(SeamCandidate {
            paint: classify(start, at),
            ..*vertex
        });
        if ends.enforced || ends.blocked {
            let first = marks.partition_point(|&value| value <= at + TOLERANCE);
            points.extend(
                marks[first..]
                    .iter()
                    .copied()
                    .take_while(|&s| s < end - TOLERANCE)
                    .map(|s| inserted(loop_arc.point_at(s), s)),
            );
        } else if !ignore_full_paint {
            let delta = as_vec(vertices[(i + 1) % vertices.len()].position) - start;
            let direction = delta.normalized();
            oversample(paint, start, delta.norm(), |step| {
                points.push(inserted(start + direction * step, 0.0));
            });
        }
    }
    select_center(&mut points, &loop_arc, &green);
    Ok((points, ends))
}

/// SeamPlacer.cpp:557–595: prove complete paint coverage before sampling.
fn fully_enforced_loop(xy: &[[f64; 2]], z: f32, reach: f32, paint: &SeamPaint) -> bool {
    if xy.len() < 3 || paint.enforcers.mesh.triangles.is_empty() {
        return false;
    }
    if paint.non_enforcers.mesh.triangles.is_empty() {
        return true; // Every relevant model surface is green.
    }
    if f64::from(reach) <= TOLERANCE {
        return false;
    }
    let (mut min, mut max) = (xy[0], xy[0]);
    for point in xy {
        min = [min[0].min(point[0]), min[1].min(point[1])];
        max = [max[0].max(point[0]), max[1].max(point[1])];
    }
    let reach = f64::from(reach);
    let z = f64::from(z);
    let low = Vec3::new(
        (min[0] - reach) as f32,
        (min[1] - reach) as f32,
        (z - reach) as f32,
    );
    let high = Vec3::new(
        (max[0] + reach) as f32,
        (max[1] + reach) as f32,
        (z + reach) as f32,
    );
    if paint.non_enforcers.intersects_box(low, high) {
        return false;
    }
    (0..xy.len()).all(|index| {
        let a = xy[index];
        let b = xy[(index + 1) % xy.len()];
        covered(paint, ([a[0], a[1], z], [b[0], b[1], z]), reach as f32, 0)
    })
}

/// SeamPlacer.cpp:579–588: recursive midpoint coverage, depth at most 8.
fn covered(paint: &SeamPaint, segment: ([f64; 3], [f64; 3]), reach: f32, depth: u32) -> bool {
    let (a, b) = segment;
    let middle = [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ];
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let radius = f64::from(reach) - 0.5 * length - TOLERANCE;
    if radius > 0.0
        && paint.enforcers.near(
            Vec3::new(middle[0] as f32, middle[1] as f32, middle[2] as f32),
            radius as f32,
        )
    {
        return true;
    }
    if depth == 8 {
        return false; // A bounded proof failure keeps the conservative paint behavior.
    }
    covered(paint, (a, middle), reach, depth + 1) && covered(paint, (middle, b), reach, depth + 1)
}

fn interval_marks(green: &[Interval], red: &[Interval], length: f64) -> Vec<f64> {
    let mut marks = Vec::new();
    for (i, range) in green.iter().enumerate() {
        let middle = (range.begin + range.end) * 0.5;
        let next = next_begin(green, i, length);
        marks.extend([range.begin, range.end, middle, (range.end + next) * 0.5]);
        let mut at = range.begin + f64::from(OVERSAMPLING);
        while at < range.end - TOLERANCE {
            marks.push(at);
            at += f64::from(OVERSAMPLING);
        }
    }
    for (i, range) in red.iter().enumerate() {
        let next = next_begin(red, i, length);
        let guard = (2.0 * TOLERANCE).min(0.25 * (next - range.end));
        marks.extend([
            range.begin,
            range.end,
            (range.begin + range.end) * 0.5,
            range.end + guard,
            next - guard,
            (range.end + next) * 0.5,
        ]);
    }
    marks
}

fn next_begin(ranges: &[Interval], i: usize, length: f64) -> f64 {
    ranges
        .get(i + 1)
        .map_or(ranges[0].begin + length, |next| next.begin)
}

fn oversample(paint: &SeamPaint, start: Vec3, length: f32, mut emit: impl FnMut(f32)) {
    if paint.enforcers.near(start, length) {
        let mut step = OVERSAMPLING;
        while step < length {
            emit(step);
            step += OVERSAMPLING;
        }
    }
}

fn select_center(points: &mut [SeamCandidate], loop_arc: &ArcLoop<'_>, green: &[Interval]) {
    let count = points.len();
    let mut longest = (0, 0);
    for i in 0..count {
        let start = (i + 1) % count;
        if points[i].paint == PaintState::Enforced || points[start].paint != PaintState::Enforced {
            continue;
        }
        let len = (0..count)
            .take_while(|offset| points[(start + offset) % count].paint == PaintState::Enforced)
            .count();
        if len > longest.1 {
            longest = (start, len);
        }
    }
    let (start, len) = longest;
    if len == 0 {
        return;
    }
    let patch = (0..len).map(|offset| (start + offset) % count);
    let sharp = patch
        .clone()
        .filter(|&i| points[i].local_ccw_angle.abs() > 55.0 * std::f32::consts::PI / 180.0)
        .collect::<Vec<_>>();
    if !sharp.is_empty() {
        points[sharp[sharp.len() / 2]].central_enforcer = true;
        return;
    }
    let middles = green
        .iter()
        .map(|range| {
            (
                loop_arc.point_at((0.5 * (range.begin + range.end)) % loop_arc.length()),
                range.end - range.begin,
            )
        })
        .collect::<Vec<_>>();
    let mut central = (start + len / 2) % count;
    let mut longest = -1.0;
    for i in patch {
        let position = as_vec(points[i].position);
        for &(middle, length) in &middles {
            if length > longest && f64::from((position - middle).norm()) <= TOLERANCE {
                central = i;
                longest = length;
            }
        }
    }
    points[central].central_enforcer = true;
}

fn as_vec(point: SeamCandidatePosition) -> Vec3 {
    Vec3::new(point.x, point.y, point.z)
}
