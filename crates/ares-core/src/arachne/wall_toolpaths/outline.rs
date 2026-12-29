use crate::geometry::{ClipperError, JoinType, Point, Polygon, offset_paths, union_polygons_paths};

use super::RawWallToolPathConfig;

mod degenerate;
mod line_grid;
mod self_intersections;

pub(super) fn prepare(
    outline: &[Polygon],
    config: RawWallToolPathConfig,
) -> Result<Vec<Polygon>, ClipperError> {
    if config.inset_count == 0 {
        return Ok(Vec::new());
    }
    let normalized = outline
        .iter()
        .cloned()
        .filter_map(normalize_polygon)
        .collect::<Vec<_>>();
    if normalized.is_empty() {
        return Ok(Vec::new());
    }
    let allowed_distance = config.wall_maximum_deviation;
    let epsilon_offset = allowed_distance / 2 - 1;
    // `WallToolPaths.cpp:495`: offset(offset(offset(outline, -eps), 2*eps), -eps).
    let contracted = offset_paths(&normalized, -(epsilon_offset as f32), JoinType::Miter, 3.0)?;
    let expanded = offset_paths(
        &contracted,
        (2 * epsilon_offset) as f32,
        JoinType::Miter,
        3.0,
    )?;
    let restored = offset_paths(&expanded, -(epsilon_offset as f32), JoinType::Miter, 3.0)?;
    let maximum_resolution = config.wall_maximum_resolution;
    let maximum_deviation = config.wall_maximum_deviation;
    // WallToolPaths.cpp:496–502: near-self-intersection displacement brackets
    // the degenerate/collinear cleanup; neither correction performs a union.
    let mut simplified = restored
        .into_iter()
        .filter_map(normalize_polygon)
        .filter_map(|polygon| {
            simplify_polygon(
                polygon,
                maximum_resolution * maximum_resolution,
                maximum_deviation * maximum_deviation,
                config.coordinate_scale.checked_scale(0.005).unwrap(),
                config.coordinate_scale.scaled_delta(0.0001) as i64,
            )
        })
        .collect::<Vec<_>>();
    self_intersections::fix(&mut simplified, epsilon_offset, config.coordinate_scale);
    degenerate::remove(&mut simplified);
    simplified = simplified.into_iter().filter_map(clean_collinear).collect();
    self_intersections::fix(&mut simplified, epsilon_offset, config.coordinate_scale);
    degenerate::remove(&mut simplified);
    // `WallToolPaths.cpp:503`: removeSmallAreas(prepared_outline, small_area_length *
    // small_area_length, false), with small_area_length = bead_width_0 / 2
    // (`WallToolPaths.cpp:80`).
    let small_area_length = config.outer_spacing as f64 / 2.0;
    remove_small_areas(&mut simplified, small_area_length * small_area_length);
    // `WallToolPaths.cpp:509`: prepared_outline = union_(prepared_outline).
    Ok(union_polygons_paths(&simplified)?
        .into_iter()
        .filter_map(normalize_polygon)
        .collect())
}

/// `WallToolPaths.cpp:353-404::removeSmallAreas` with `remove_holes = false`:
/// small outlines are swapped to the tail and truncated; small holes stay in
/// place, and the tail-removal loop (`:393-402`) truncates one kept element per
/// hole whose first point lies inside a removed outline (the move writes back
/// into `small_holes`, so only the truncation takes effect).
fn remove_small_areas(thiss: &mut Vec<Polygon>, min_area_size: f64) {
    let mut new_end = thiss.len();
    let mut small_holes: Vec<Polygon> = Vec::new();
    let mut index = 0;
    while index < new_end {
        let area = thiss[index].area();
        if area.abs() < min_area_size && area >= 0.0 {
            new_end -= 1;
            if index < new_end {
                thiss.swap(index, new_end);
                continue;
            }
            break;
        }
        if area.abs() < min_area_size {
            small_holes.push(thiss[index].clone());
        }
        index += 1;
    }
    let removed_outlines_start = new_end;
    for hole_index in (0..small_holes.len()).rev() {
        for outline_index in removed_outlines_start..thiss.len() {
            let first_point = small_holes[hole_index].points()[0];
            if thiss[outline_index].contains(&first_point) {
                new_end -= 1;
                small_holes[hole_index] = thiss[new_end].clone();
                break;
            }
        }
    }
    thiss.truncate(new_end);
}

fn normalize_polygon(polygon: Polygon) -> Option<Polygon> {
    let mut points = polygon.into_points();
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    (points.len() >= 3).then(|| Polygon::new(points))
}

/// `WallToolPaths.cpp:417-490::removeColinearEdges`: each pass keeps the
/// original point ordering while removing near-collinear vertices and skipping
/// the point immediately following each removed vertex. The skip-index state
/// is carried into the next pass until no vertex is removed.
fn clean_collinear(polygon: Polygon) -> Option<Polygon> {
    let max_deviation_angle = 0.005_f64;
    let mut points = polygon.into_points();
    loop {
        let mut num_removed_in_iteration = 0_usize;
        let mut process_indices = vec![true; points.len()];
        loop {
            let pathlen = points.len();
            if pathlen <= 3 {
                return (pathlen == 3).then(|| Polygon::new(points));
            }
            let (new_path, skip_indices, go) =
                clean_collinear_pass(&points, &process_indices, max_deviation_angle);
            num_removed_in_iteration += pathlen - new_path.len();
            points = new_path;
            process_indices = skip_indices;
            if !go {
                break;
            }
        }
        if num_removed_in_iteration == 0 {
            return (points.len() >= 3).then(|| Polygon::new(points));
        }
    }
}

fn clean_collinear_pass(
    source: &[Point],
    process_indices: &[bool],
    max_deviation_angle: f64,
) -> (Vec<Point>, Vec<bool>, bool) {
    let pathlen = source.len();
    let mut skip_indices = vec![false; pathlen];
    let mut new_path = Vec::new();
    let mut go = false;
    let mut point_idx = 0_usize;
    while point_idx < pathlen {
        if !process_indices[point_idx] {
            new_path.push(source[point_idx]);
            point_idx += 1;
            continue;
        }
        if point_idx == pathlen - 1 && skip_indices[0] {
            skip_indices[new_path.len()] = true;
            go = true;
            new_path.push(source[point_idx]);
            break;
        }
        let previous = source[(point_idx + pathlen - 1) % pathlen];
        let point = source[point_idx];
        let next = source[(point_idx + 1) % pathlen];
        let mut angle = get_angle_left(previous, point, next);
        if angle >= std::f32::consts::PI {
            angle -= std::f32::consts::PI;
        }
        if f64::from(angle) > max_deviation_angle
            && f64::from(angle) < std::f64::consts::PI - max_deviation_angle
        {
            new_path.push(point);
        } else if point_idx != pathlen - 1 {
            skip_indices[new_path.len()] = true;
            go = true;
            new_path.push(next);
            point_idx += 1;
        }
        point_idx += 1;
    }
    (new_path, skip_indices, go)
}

/// `linearAlg2D.hpp:48-72::getAngleLeft`.
fn get_angle_left(a: Point, b: Point, c: Point) -> f32 {
    let ba = (a.x() - b.x(), a.y() - b.y());
    let bc = (c.x() - b.x(), c.y() - b.y());
    let dott = ba.0 * bc.0 + ba.1 * bc.1;
    let det = ba.0 * bc.1 - ba.1 * bc.0;
    if det == 0 {
        if (ba.0 != 0 && (ba.0 > 0) == (bc.0 > 0)) || (ba.0 == 0 && (ba.1 > 0) == (bc.1 > 0)) {
            0.0
        } else {
            std::f32::consts::PI
        }
    } else {
        let angle = (-(det as f64).atan2(dott as f64)) as f32;
        if angle >= 0.0 {
            angle
        } else {
            (std::f64::consts::PI * 2.0 + f64::from(angle)) as f32
        }
    }
}

fn simplify_polygon(
    polygon: Polygon,
    smallest_segment_squared: i64,
    allowed_error_squared: i64,
    tiny_distance: i64,
    collinear_tolerance: i64,
) -> Option<Polygon> {
    let points = polygon.into_points();
    if points.len() <= 3 {
        return (points.len() == 3).then(|| Polygon::new(points));
    }
    let tiny_squared = tiny_distance * tiny_distance;
    let collinear_squared = collinear_tolerance * collinear_tolerance;
    let mut state = SimplifyState {
        output: Vec::with_capacity(points.len()),
        previous: *points.last().unwrap(),
        previous_previous: points[points.len() - 2],
        accumulated_area: cross(*points.last().unwrap(), points[0]),
    };
    for point_index in 0..points.len() {
        let mut current = points[point_index];
        let next = if point_index + 1 < points.len() {
            points[point_index + 1]
        } else if state.output.len() > 1 {
            state.output[0]
        } else {
            points[0]
        };
        let removed_area_next = cross(current, next);
        state.accumulated_area += removed_area_next;
        let length_squared = squared_distance(current, state.previous);
        if length_squared < tiny_squared {
            continue;
        }
        let removed_area = state.accumulated_area + cross(next, state.previous);
        let base_squared = squared_distance(next, state.previous);
        if base_squared == 0 {
            continue;
        }
        let height_squared =
            (removed_area as f64 * removed_area as f64 / base_squared as f64) as i64;
        if height_squared <= collinear_squared
            && distance_to_infinite(current, state.previous, next) <= collinear_tolerance as f64
        {
            continue;
        }
        if length_squared < smallest_segment_squared && height_squared <= allowed_error_squared {
            let next_length_squared = squared_distance(current, next);
            if next_length_squared <= 4 * smallest_segment_squared {
                continue;
            }
            let Some(intersection) =
                infinite_intersection(state.previous_previous, state.previous, current, next)
            else {
                state.retain(current, removed_area_next);
                continue;
            };
            let double_squared = |left: Point, right: Point| {
                let dx = left.x() as f64 - right.x() as f64;
                let dy = left.y() as f64 - right.y() as f64;
                dx * dx + dy * dy
            };
            if distance_to_infinite(intersection, state.previous, current).powi(2)
                <= allowed_error_squared as f64
                && double_squared(intersection, state.previous) <= smallest_segment_squared as f64
                && double_squared(intersection, next) <= smallest_segment_squared as f64
            {
                current = intersection;
                state.replace_previous();
            }
        }
        state.retain(current, removed_area_next);
    }
    (state.output.len() >= 3).then(|| Polygon::new(state.output))
}

struct SimplifyState {
    output: Vec<Point>,
    accumulated_area: i64,
    previous_previous: Point,
    previous: Point,
}

impl SimplifyState {
    fn replace_previous(&mut self) {
        if self.output.pop().is_some() {
            self.previous = self.previous_previous;
        }
    }

    fn retain(&mut self, current: Point, removed_area_next: i64) {
        self.accumulated_area = removed_area_next;
        self.previous_previous = self.previous;
        self.previous = current;
        self.output.push(current);
    }
}

fn cross(left: Point, right: Point) -> i64 {
    left.x() * right.y() - left.y() * right.x()
}

fn squared_distance(left: Point, right: Point) -> i64 {
    let dx = left.x() - right.x();
    let dy = left.y() - right.y();
    dx * dx + dy * dy
}

fn distance_to_infinite(point: Point, start: Point, end: Point) -> f64 {
    let dx = (end.x() - start.x()) as f64;
    let dy = (end.y() - start.y()) as f64;
    let numerator =
        (dy * (point.x() - start.x()) as f64 - dx * (point.y() - start.y()) as f64).abs();
    numerator / (dx * dx + dy * dy).sqrt()
}

fn infinite_intersection(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let ab = ((b.x() - a.x()) as f64, (b.y() - a.y()) as f64);
    let cd = ((d.x() - c.x()) as f64, (d.y() - c.y()) as f64);
    let denominator = ab.0 * cd.1 - ab.1 * cd.0;
    if denominator.abs() < 1.0e-4 {
        return None;
    }
    let ac = ((c.x() - a.x()) as f64, (c.y() - a.y()) as f64);
    let t = (ac.0 * cd.1 - ac.1 * cd.0) / denominator;
    let x = a.x() as f64 + t * ab.0;
    let y = a.y() as f64 + t * ab.1;
    (x.is_finite() && y.is_finite()).then(|| Point::new(x as i64, y as i64))
}
