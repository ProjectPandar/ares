//! `TimelapsePosPicker` by-layer port (`GCode/TimelapsePosPicker.cpp`).
//!
//! Corpus scope: `pick_pos_for_curr_layer` for by-layer prints — the
//! safe area is the picture extruder's printable region minus the object
//! projections (offset by `extruder_clearance_radius / 2`) and the camera
//! limit areas (first-quadrant bboxes inflated by `√2 · (int(radius) / 2)`),
//! opened by 5 mm, and the picked position is the boundary candidate with
//! the minimum penalty: target-to-candidate L1 when engaged, otherwise
//! `|curr − cand|₁ − ⅓ |cand|₁` (camera at the origin). Traditional by-layer
//! picking also excludes the prepared wipe tower. Raft, rod limits and
//! by-object picking remain outside this port.

use crate::geometry::{self, BoundingBox, ClipperError, ExPolygon, Point, Polygon};
use crate::options::Nullable;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{footprint, wipe_tower};

mod object_exclusions;
use object_exclusions::ObjectExclusions;

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct PickerCache {
    exclusions: Option<ObjectExclusions>,
    all_layer_pos: Option<(i32, i32)>,
}

const FILTER_THRESHOLD_MM: f64 = 5.0;
const CANDIDATE_SEGMENT_MM: f64 = 5.0;

/// Scaled millimeters (`Slic3r::scale_`, SCALING_FACTOR 1e-6). Upstream
/// `coord_t(scale_(...))` sites truncate; `Point{scale_(...)}`
/// brace-init selects `Point(double, double)`, which ROUNDS.
fn scale(value: f64) -> i64 {
    (value * 1.0e6) as i64
}

fn scale_round(value: f64) -> i64 {
    (value * 1.0e6).round() as i64
}

/// `Point{unscale_(res.x()), unscale_(res.y())}` selects the
/// `Point(double, double)` constructor — rounding, not truncation.
fn unscale(value: i64) -> i64 {
    (value as f64 * 1.0e-6).round() as i64
}

fn scaled_polygon(points: &[(f64, f64)]) -> Polygon {
    Polygon::new(
        points
            .iter()
            .map(|&(x, y)| Point::new(scale(x), scale(y)))
            .collect(),
    )
}

fn bounding_box_polygon(bounds: (f64, f64, f64, f64)) -> Polygon {
    let (min_x, min_y, max_x, max_y) = bounds;
    Polygon::new(vec![
        Point::new(scale_round(min_x), scale_round(min_y)),
        Point::new(scale_round(max_x), scale_round(min_y)),
        Point::new(scale_round(max_x), scale_round(max_y)),
        Point::new(scale_round(min_x), scale_round(max_y)),
    ])
}

/// Camera limit (`get_limit_area_for_camera`, `TimelapsePosPicker.cpp:361-363`): the object bbox
/// inflated by `√2 · (int(radius) / 2)`, constrained to the first quadrant. The member is an int
/// (`TimelapsePosPicker.hpp:83`), so the clearance truncates and the halving is integer division.
fn camera_limit_polygon(bounds: (f64, f64, f64, f64), clearance_radius: f64) -> Polygon {
    let inflate = std::f64::consts::SQRT_2 * f64::from(clearance_radius as i32 / 2);
    let (min_x, min_y, max_x, max_y) = (
        (bounds.0 - inflate).max(0.0),
        (bounds.1 - inflate).max(0.0),
        (bounds.2 + inflate).max(0.0),
        (bounds.3 + inflate).max(0.0),
    );
    Polygon::new(vec![
        Point::new(0, 0),
        Point::new(scale_round(max_x), scale_round(min_y)),
        Point::new(scale_round(max_x), scale_round(max_y)),
        Point::new(scale_round(min_x), scale_round(max_y)),
    ])
}

fn polygon_to_expolygon(polygon: Polygon) -> ExPolygon {
    ExPolygon::new(polygon, Vec::new())
}

fn expolygon_contains(expolygon: &ExPolygon, point: Point) -> bool {
    expolygon.contour().contains(&point)
        && !expolygon.holes().iter().any(|hole| hole.contains(&point))
}

/// `pick_pos_internal` for by-layer mode (no path-collision check): the
/// minimum-penalty boundary candidate.
fn pick_pos_internal(
    current: Point,
    safe_areas: &[ExPolygon],
    target: Option<Point>,
) -> Option<(i64, i64)> {
    if safe_areas
        .iter()
        .any(|area| expolygon_contains(area, current))
    {
        return Some((unscale(current.x()), unscale(current.y())));
    }

    let segment = scale(CANDIDATE_SEGMENT_MM) as f64;
    let mut best: Option<(f64, Point)> = None;
    let mut consider = |candidate: Point| {
        // pick_pos_internal (:406–414) replaces the camera score only for an engaged target.
        let penalty = match target {
            Some(target) => {
                ((target.x() - candidate.x()).abs() + (target.y() - candidate.y()).abs()) as f64
            }
            None => {
                (current.x() - candidate.x()).abs() as f64
                    + (current.y() - candidate.y()).abs() as f64
                    - (candidate.x().abs() + candidate.y().abs()) as f64 / 3.0
            }
        };
        if best.is_none_or(|(best_penalty, _)| penalty < best_penalty) {
            best = Some((penalty, candidate));
        }
    };

    for area in safe_areas {
        let mut rings = Vec::with_capacity(1 + area.holes().len());
        rings.push(area.contour().clone());
        rings.extend(area.holes().iter().cloned());
        for ring in rings {
            consider_ring(&ring, segment, &mut consider);
        }
    }
    best.map(|(_, point)| (unscale(point.x()), unscale(point.y())))
}

/// Boundary candidates from one ring (`TimelapsePosPicker.cpp::pick_pos_internal`).
fn consider_ring(ring: &Polygon, segment: f64, consider: &mut impl FnMut(Point)) {
    let points = ring.points();
    for index in 0..points.len() {
        let start = points[index];
        let end = points[(index + 1) % points.len()];
        let delta_x = end.x() - start.x();
        let delta_y = end.y() - start.y();
        let length_l1 = (delta_x.abs() + delta_y.abs()) as f64;
        if length_l1 < segment {
            consider(start);
            continue;
        }
        let steps = (length_l1 / segment) as i64;
        let step_x = (delta_x as f64 * segment / length_l1) as i64;
        let step_y = (delta_y as f64 * segment / length_l1) as i64;
        for step in 0..=steps {
            consider(Point::new(
                start.x() + step_x * step,
                start.y() + step_y * step,
            ));
        }
    }
}

/// `TimelapsePosPicker.cpp:106–121,274–291`: offset the translated, unrotated
/// tower rectangle. The fake tower's position is truncated before scaling.
fn tower_keepout(
    (bounds, [x, y]): (BoundingBox, [f32; 2]),
    factor: f64,
    clearance: f64,
) -> Result<Option<Polygon>, ClipperError> {
    let x = scale_round(f64::from(x.trunc()));
    let y = scale_round(f64::from(y.trunc()));
    let convert = |coord| scale_round(coord as f64 * factor);
    let (left, right) = (convert(bounds.min().x()) + x, convert(bounds.max().x()) + x);
    let (bottom, top) = (convert(bounds.min().y()) + y, convert(bounds.max().y()) + y);
    let rectangle = Polygon::new(vec![
        Point::new(left, bottom),
        Point::new(right, bottom),
        Point::new(right, top),
        Point::new(left, top),
    ]);
    let radius = (clearance * 0.5 * 1.0e6) as f32;
    Ok(
        geometry::raw_offset_paths(&[rectangle], radius, geometry::JoinType::Miter, 3.0)?
            .into_iter()
            .next(),
    )
}

/// The picture-extruder safe-area position; `None` leaves the default (0, 0) placeholders.
pub(super) fn position(
    (traversal, cache, xy_offset): (&PreparedPostClassicTraversal, &mut PickerCache, (f64, f64)),
    tower: Option<&wipe_tower::Integration>,
    (picture_extruder, current_extruder): (usize, usize),
    layer_z: f64,
    target: Option<Point>,
) -> Option<(i32, i32)> {
    let full = &traversal.resolved.views.full;
    // `TimelapsePosPicker.cpp:37–39,515–518,591–595`: height gap for the non-liftable photo head.
    let height_gap = if current_extruder != picture_extruder
        && full.project.print.nozzle_diameter.0.len() > 1
        && let [Nullable::Value(left), Nullable::Value(right), ..] = full
            .printer
            .remaining
            .extruder_printable_height
            .0
            .as_slice()
        && picture_extruder != usize::from(left.0 >= right.0)
    {
        (left.0 - right.0).abs() as i32 as f32
    } else {
        0.0
    };
    let print = &full.process.print;
    if print.timelapse_type == crate::ProcessTimelapseType::Smooth {
        // `pick_pos_for_all_layer` checks clearance before using the cached position (:585–599).
        if print.print_sequence == crate::ProcessPrintSequence::ByObject
            || layer_z < f64::from(height_gap)
        {
            return None;
        }
        return Some(*cache.all_layer_pos.get_or_insert_with(|| {
            pick_by_layer(
                traversal,
                (&mut cache.exclusions, xy_offset, None),
                None,
                picture_extruder,
                None,
            )
            .unwrap_or_default()
        }));
    }
    // Layer::print_z stays double until the float z_low assignment (:155–159).
    let z_low = (layer_z - f64::from(height_gap)) as f32;
    if z_low <= 0.0 {
        return None;
    }
    let z_range = (z_low as i32, (layer_z as f32) as i32);
    pick_by_layer(
        traversal,
        (&mut cache.exclusions, xy_offset, Some(z_range)),
        tower,
        picture_extruder,
        target,
    )
}

type LayerExclusionContext<'a> = (
    &'a mut Option<ObjectExclusions>,
    (f64, f64),
    Option<(i32, i32)>,
);

fn pick_by_layer(
    traversal: &PreparedPostClassicTraversal,
    (exclusions, xy_offset, z_range): LayerExclusionContext<'_>,
    tower: Option<&wipe_tower::Integration>,
    picture_extruder: usize,
    target: Option<Point>,
) -> Option<(i32, i32)> {
    let print = &traversal.resolved.views.full.process.print;
    let printer = &traversal.resolved.views.full.printer;
    let clearance_radius = printer.remaining.extruder_clearance_radius.0;
    let bed = scaled_polygon(
        &printer
            .remaining
            .printable_area
            .0
            .iter()
            .map(|point| (point.x, point.y))
            .collect::<Vec<_>>(),
    );
    let bed_exclude = scaled_polygon(
        &printer
            .remaining
            .bed_exclude_area
            .0
            .iter()
            .map(|point| (point.x, point.y))
            .collect::<Vec<_>>(),
    );

    let tower = if print.timelapse_type == crate::ProcessTimelapseType::Traditional
        && print.print_sequence == crate::ProcessPrintSequence::ByLayer
        && let Some(footprint) = tower
            .and_then(|tower| tower.timelapse_footprint(print.wipe_tower_rotation_angle.0 as f32))
    {
        tower_keepout(footprint, traversal.scale.factor(), clearance_radius).ok()?
    } else {
        None
    };
    // TimelapsePosPicker.cpp:124: subtract the tower after the bed exclusions.
    let mut printable = if let Some(tower) = tower {
        let bed = geometry::difference_polygons_paths(&[bed], &[bed_exclude]).ok()?;
        geometry::difference_polygons_ex(&bed, &[tower]).ok()?
    } else {
        geometry::difference_polygons_ex(&[bed], &[bed_exclude]).ok()?
    };
    if let Some(area) = printer
        .remaining
        .extruder_printable_area
        .0
        .get(picture_extruder)
    {
        let extruder_area = scaled_polygon(
            &area
                .iter()
                .map(|point| (point.x, point.y))
                .collect::<Vec<_>>(),
        );
        printable = geometry::intersection_polygons_ex(&[extruder_area], &printable).ok()?;
    }

    let (center, unplaceable) = if let Some(z_range) = z_range
        && print.print_sequence == crate::ProcessPrintSequence::ByLayer
        && traversal
            .resolved
            .objects
            .iter()
            .all(|obj| obj.object.raft_layers.0 == 0)
    {
        let exclusions = match exclusions {
            Some(exclusions) => exclusions,
            None => exclusions
                .insert(ObjectExclusions::new(traversal, xy_offset, clearance_radius).ok()?),
        };
        (exclusions.center(), exclusions.on_layer(z_range).ok()?)
    } else {
        single_box_exclusions(footprint::model_bounds(traversal)?, clearance_radius).ok()?
    };
    let safe = geometry::difference_ex(&printable, &unplaceable).ok()?;
    let safe = geometry::opening_ex(
        &safe,
        scale(FILTER_THRESHOLD_MM) as f32,
        geometry::JoinType::Miter,
        3.0,
    )
    .ok()?;
    if safe.is_empty() {
        return None;
    }

    pick_pos_internal(center, &safe, target).map(|(x, y)| (x as i32, y as i32))
}

fn single_box_exclusions(
    bounds: (f64, f64, f64, f64),
    clearance: f64,
) -> Result<(Point, Vec<ExPolygon>), ClipperError> {
    let projection = geometry::offset_expolygon(
        &polygon_to_expolygon(bounding_box_polygon(bounds)),
        scale(clearance * 0.5) as f32,
        geometry::JoinType::Miter,
        3.0,
    )?;
    let camera = camera_limit_polygon(bounds, clearance);
    let unplaceable = geometry::union_expolygons(&projection, &[polygon_to_expolygon(camera)])?;
    let center = Point::new(
        scale_round((bounds.0 + bounds.2) * 0.5),
        scale_round((bounds.1 + bounds.3) * 0.5),
    );
    Ok((center, unplaceable))
}
