//! `GCode.cpp:8603-8669` (`wipe_before_external_loop`): compute the inward
//! de-retraction hop from the already-clipped loop paths (`ExtrusionEntity.cpp:330-345`)
//! while preserving full-loop orientation (`loop.polygon().is_counter_clockwise()`).

use super::super::{
    EmitState, LayerGeometry,
    features::{PathProperties, ZProfile},
};
use super::inward::{ccw_angle, clipped_last, loop_is_counter_clockwise};
use crate::project_slice::perimeters::classic::{
    chained_loops::{ExtrusionLoop, ExtrusionLoopRole},
    materialize::{ExtrusionRole, Point3, ZKind},
};

pub(super) fn append(
    output: &mut Vec<u8>,
    (loop_, path_count, remaining_clip): (&ExtrusionLoop, usize, f64),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
    region_perimeters: &[Vec<(i64, i64)>],
) -> Result<(), crate::SliceError> {
    let paths = &loop_.paths;
    if !state.options.wipe_before_external_loop || path_count == 0 || region_perimeters.len() <= 1 {
        return Ok(());
    }
    let first = &paths[0];
    if first.role != ExtrusionRole::ExternalPerimeter {
        return Ok(());
    }
    // `GCode.cpp:8583,8603-8617`: `loop.clip_end(clip_length, &paths)` runs
    // before reading `paths.front().polyline.points[1]` and
    // `paths.back().polyline.points.back()`. When clipping leaves a single
    // path, `paths.front()` and `paths.back()` share the clipped tail.
    let clipped_tail = clipped_last(
        &paths[path_count - 1],
        remaining_clip / geometry.scale.factor(),
        geometry.scale,
    );
    if clipped_tail.len() < 2 {
        return Ok(());
    }
    let first_points = if path_count == 1 {
        clipped_tail.as_ref()
    } else {
        first.polyline.points.as_slice()
    };
    if first_points.len() < 2 {
        return Ok(());
    }
    let current = first_points[0];
    let previous = first_points[1];
    let mut next = *clipped_tail.last().unwrap();
    if next.x == current.x && next.y == current.y {
        next = clipped_tail[clipped_tail.len() - 2];
    }
    let mut a = next;
    let mut b = previous;
    let is_hole = loop_.role == ExtrusionLoopRole::Hole;
    let counter_clockwise = loop_is_counter_clockwise(paths);
    if is_hole != counter_clockwise {
        std::mem::swap(&mut a, &mut b);
    }
    let mut angle = ccw_angle(current, a, b) / 3.0;
    if is_hole != counter_clockwise {
        angle = -angle;
    }
    let dx = (next.x - current.x) as f64;
    let dy = (next.y - current.y) as f64;
    let length = dx.hypot(dy);
    if length == 0.0 {
        return Ok(());
    }
    // `GCode.cpp:8638`: `dist = std::min(scaled(nozzle_diam) * 0.5,
    // scaled(paths.front().width) * 0.5)` — `scaled<coord_t>`
    // (`Point.hpp:662-668`) divides in the operand's own float domain
    // (the f32 width by f32(SCALING_FACTOR), the f64 nozzle by
    // f64(SCALING_FACTOR)) and truncates each to coord_t before the
    // min; only then is the result halved.
    let scaled_nozzle = (state.options.nozzle_diameter / geometry.scale.factor()) as i64;
    let scaled_width = (first.width / (geometry.scale.factor() as f32)) as i64;
    let maximum = scaled_nozzle.min(scaled_width) as f64 * 0.5;
    let base_x = (current.x as f64 + dx * (2.0 * maximum / length)) as i64 as f64;
    let base_y = (current.y as f64 + dy * (2.0 * maximum / length)) as i64 as f64;
    let (sine, cosine) = angle.sin_cos();
    let x = current.x as f64 + cosine * (base_x - current.x as f64)
        - sine * (base_y - current.y as f64);
    let y = current.y as f64
        + sine * (base_x - current.x as f64)
        + cosine * (base_y - current.y as f64);
    let point = crate::geometry::Point::new(x.round() as i64, y.round() as i64);
    // `discoveredTouchingLines > 1` (`GCode.cpp:8649-8668`): the hop
    // only de-retracts when the point sits inside the model — at least
    // two region perimeter entities must have a segment within one
    // nozzle diameter of it (the wall itself plus a neighbour). The
    // `:8653` query passes `scale_(nozzle_diam)` to
    // `LinesDistancer::all_lines_in_radius` (`AABBTreeLines.hpp:361-364`),
    // and `AABBTreeIndirect.hpp:650` accepts only
    // `sqr_dist < squared_distance_limit`; the nozzle-diameter boundary
    // itself is not touching.
    let nozzle_radius = state.options.nozzle_diameter / geometry.scale.factor();
    let mut touching = 0;
    for polyline in region_perimeters {
        if polyline
            .windows(2)
            .any(|segment| point_segment_distance(point, segment) < nozzle_radius)
        {
            touching += 1;
            if touching > 1 {
                break;
            }
        }
    }
    if touching <= 1 {
        return Ok(());
    }
    let contoured = first.z_kind.is_some();
    let fake_points = [
        Point3 {
            x: point.x(),
            y: point.y(),
            z: 0,
        },
        Point3 {
            x: current.x,
            y: current.y,
            z: 0,
        },
    ];
    super::super::path::emit_force_no_extrusion(
        output,
        [(point.x(), point.y()), (current.x, current.y)].into_iter(),
        PathProperties {
            explicit_z: contoured.then_some(ZProfile {
                points: &fake_points,
                kind: ZKind::Contoured,
            }),
            mm3_per_mm: 0.0,
            width: first.width,
            height: first.height,
            feature: "Outer wall",
            is_perimeter: true,
            is_support: false,
            end_clip: 0.0,
            fitting: &[],
            slope: None,
        },
        geometry,
        state,
    )
}

/// Distance from a scaled point to a scaled segment
/// (`AABBTreeLines::all_lines_in_radius` semantics for one segment).
fn point_segment_distance(point: crate::geometry::Point, segment: &[(i64, i64)]) -> f64 {
    let (ax, ay) = (segment[0].0 as f64, segment[0].1 as f64);
    let (bx, by) = (segment[1].0 as f64, segment[1].1 as f64);
    let (px, py) = (point.x() as f64, point.y() as f64);
    let dx = bx - ax;
    let dy = by - ay;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= 0.0 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0);
    (px - (ax + t * dx)).hypot(py - (ay + t * dy))
}
