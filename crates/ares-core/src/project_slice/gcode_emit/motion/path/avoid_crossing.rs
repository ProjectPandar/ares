//! Reduce-crossing-wall travel routing — a source-cited port of
//! `AvoidCrossingPerimeters::travel_to` (`GCode/AvoidCrossingPerimeters.cpp:
//! 1233-1312`) over the layer boundary.

mod boundary;
mod router;
mod safe_zone;

use crate::{
    SliceError, geometry::Point, options::FloatOrPercent, project_slice::gcode_emit::motion::arc,
};

/// `init_layer`'s safe zone and lazily initialized `m_internal` boundary.
#[derive(Clone)]
pub(in crate::project_slice::gcode_emit) struct Boundary {
    safe_zone: Option<safe_zone::SafeZone>,
    internal: Option<boundary::Boundary>,
    external: Option<boundary::Boundary>,
}
use super::super::state::{AvoidCrossingGeometry, LayerGeometry};

/// `Geometry.hpp::segments_intersect`: preserve its endpoint-contact branch,
/// rather than substituting the intersection-point collector's predicate.
pub(super) fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    let sides = |a: Point, b: Point, c: Point, d: Point| {
        let cross_sign = |p: Point| {
            let dx = i128::from(b.x()) - i128::from(a.x());
            let dy = i128::from(b.y()) - i128::from(a.y());
            let px = i128::from(p.x()) - i128::from(a.x());
            let py = i128::from(p.y()) - i128::from(a.y());
            (dx * py - dy * px).signum()
        };
        (cross_sign(c), cross_sign(d))
    };
    let first = sides(a, b, c, d);
    let second = sides(c, d, a, b);
    let test_first = first.0 * first.1;
    let test_second = second.0 * second.1;
    if test_first > 0 || test_second > 0 {
        return false;
    }
    if test_first != 0 || test_second != 0 {
        return true;
    }
    if first != (0, 0) {
        return false;
    }
    let axis = if (b.x() - a.x()).abs() > (b.y() - a.y()).abs() {
        Point::x
    } else {
        Point::y
    };
    let (i, j) = (axis(a).min(axis(b)), axis(a).max(axis(b)));
    let (k, l) = (axis(c).min(axis(d)), axis(c).max(axis(d)));
    (i..=j).contains(&k) || (k..=l).contains(&i)
}

pub(super) struct Request<'a> {
    pub(super) start: arc::Point,
    pub(super) end: arc::Point,
    pub(super) geometry: LayerGeometry<'a>,
    pub(super) offset: (f64, f64),
    /// `gcodegen.origin()` — the planning origin `set_origin(unscale(
    /// instance.shift))` maintains (`GCode.cpp:5385`), i.e. `state.origin`;
    /// the emission `offset` minus the extruder offset. Only the external
    /// planner consumes it (`AvoidCrossingPerimeters.cpp:1237-1240`).
    pub(super) origin: (f64, f64),
    pub(super) extruder_offset: (f64, f64),
    /// `m_use_external_mp_once` — route along the chunk-wide hole boundary
    /// (`AvoidCrossingPerimeters.cpp:1553-1556`).
    pub(super) use_external: bool,
    /// `print.max_travel_detour_distance` — detour cap consumed at
    /// `AvoidCrossingPerimeters.cpp:1291-1302`. `Float(0)`/non-positive
    /// disables the cap (`opt.value > 0` gate).
    pub(super) max_detour: FloatOrPercent,
}

/// Initialize the layer safe zone; routing geometry is built only after a
/// travel fails containment (`AvoidCrossingPerimeters.cpp:1250-1258`).
pub(in crate::project_slice::gcode_emit) fn build_boundary(
    geometry: &LayerGeometry<'_>,
) -> Result<Boundary, crate::geometry::ClipperError> {
    Ok(Boundary {
        safe_zone: safe_zone::build(&geometry.avoid_crossing)?,
        internal: None,
        external: None,
    })
}

/// Route `start`→`end` along the boundary contours, mirroring
/// `AvoidCrossingPerimeters::travel_to`. Rebuild the cached internal boundary
/// when either endpoint leaves its original (pre-EdgeGrid expansion) bounds.
/// Return the points after the start in G-code millimetres: none when
/// `Polyline::append` has collapsed the route to a single point.
/// A `BuildResult::Unavailable` internal/external boundary maps to upstream's
/// `{start, end}` straight travel (`AvoidCrossingPerimeters.cpp:1259-1264`
/// and `:1284-1288` — the `!boundaries.empty()` gate fails and `result_pl`
/// stays the `{start, end}` default); Clipper/overflow failures propagate.
pub(super) fn route(
    request: Request<'_>,
    boundary: &mut Boundary,
) -> Result<Vec<arc::Point>, SliceError> {
    let Request {
        start,
        end,
        geometry,
        offset,
        origin,
        extruder_offset,
        use_external,
        max_detour,
    } = request;
    let scale = geometry.scale;
    // The mm cursor round-trips through `unscale(int) + offset`, which lands
    // a few ULPs below the exact value; a truncating cast would drop one
    // lattice unit and skew every route waypoint (qVMcEP X3946461 vs
    // upstream's exact X3946462). Upstream routes on `m_last_pos` ints, so
    // round the conversion back to the originating integer.
    let to_scaled = |point: arc::Point| -> Result<crate::geometry::Point, SliceError> {
        Ok(crate::geometry::Point::new(
            scale
                .checked_scale_rounded(point.x - offset.0)
                .ok_or_else(|| {
                    SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
                })?,
            scale
                .checked_scale_rounded(point.y - offset.1)
                .ok_or_else(|| {
                    SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
                })?,
        ))
    };
    let scaled_start = to_scaled(start)?;
    let scaled_end = to_scaled(end)?;
    // `Point::new_scale(gcodegen.origin())` — the use_external planning
    // frame's `scaled_origin` (`AvoidCrossingPerimeters.cpp:1257-1262`).
    // External routing shifts `[start, end]` by `+scaled_origin` into world
    // coordinates (`get_boundary_external`'s plate frame) and translates the
    // resulting polyline back by `-scaled_origin` (`:1327-1328`).
    // `checked_scale` truncates exactly like upstream `coord_t(scale_(v))`.
    let scaled_origin = Point::new(
        scale.checked_scale(origin.0).ok_or_else(|| {
            SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
        })?,
        scale.checked_scale(origin.1).ok_or_else(|| {
            SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
        })?,
    );
    let normal_support_below = geometry
        .support_islands
        .and_then(|layer| layer.normal_support_below);
    let is_support_layer = normal_support_below.is_some();
    // AvoidCrossingPerimeters.cpp:1255-1275: support layers always take the
    // internal route; non-support layers route only when outside the safe zone;
    // the external planner is entered without the safe-zone gate.
    let route_internal = !use_external
        && (is_support_layer
            || boundary
                .safe_zone
                .as_ref()
                .is_some_and(|zone| !zone.contains(scaled_start, scaled_end)));
    if !route_internal && !use_external {
        return Ok(vec![end]);
    }
    if boundary
        .internal
        .as_ref()
        .is_none_or(|internal| !internal.contains(scaled_start) || !internal.contains(scaled_end))
        && !use_external
    {
        let built = if let Some((layer, spacing)) = geometry
            .support_islands
            .and_then(|layer| Some((layer, layer.scaled_default_perimeter_spacing?)))
        {
            // `get_boundary` (:1122-1134) insets the support layer's own slices,
            // not those of the object layer printed with it.
            let avoid_crossing = AvoidCrossingGeometry {
                layer_slices: layer.slices,
                ..geometry.avoid_crossing
            };
            boundary::Boundary::build_with_spacing(
                &avoid_crossing,
                scale,
                [scaled_start, scaled_end],
                spacing,
                normal_support_below,
            )
        } else {
            boundary::Boundary::build(&geometry.avoid_crossing, scale, [scaled_start, scaled_end])
        };
        boundary.internal = match built {
            Err(error) => {
                return Err(SliceError::InvalidInput(format!(
                    "avoid-crossing internal boundary: {error:?}"
                )));
            }
            // `travel_to` (:1259–1264, :1285–1288) skips an empty internal
            // boundary and returns {start, end}.
            Ok(boundary::BuildResult::Unavailable) | Ok(boundary::BuildResult::Empty) => {
                boundary.internal = None;
                return Ok(vec![end]);
            }
            Ok(boundary::BuildResult::Ready(internal)) => Some(internal),
        };
    }
    let router_spacing = geometry
        .support_islands
        .and_then(|layer| layer.scaled_default_perimeter_spacing)
        .unwrap_or(geometry.avoid_crossing.perimeter_spacing);
    let path = if use_external {
        let Some(path) = external_path(
            &mut boundary.external,
            ExternalPathInput {
                slices: geometry.avoid_crossing.chunk_slices,
                chunk_spacing: geometry.avoid_crossing.chunk_perimeter_spacing,
                router_spacing,
                scaled_origin,
                ends: [scaled_start, scaled_end],
                scale,
                max_detour,
            },
        )?
        else {
            return Ok(vec![end]);
        };
        path
    } else {
        let internal = boundary.internal.as_ref().expect("built above");
        route_scaled(
            internal,
            [scaled_start, scaled_end],
            router_spacing,
            scale,
            max_detour,
        )?
    };
    let mut output = Vec::with_capacity(path.len());
    // Upstream restores the original endpoints after routing (which may nudge
    // them), then emits each interior point, even if formatting rounds two
    // distinct points to the same command. `Polyline::append` suppresses equal
    // integer endpoints, yielding a singleton.
    if path.len() < 2 {
        return Ok(output);
    }
    // `point_to_gcode` (`GCode.cpp:11644-11648`) subtracts the extruder offset last.
    for point in &path[1..path.len() - 1] {
        output.push(arc::Point {
            x: scale.unscale(point.x()) + origin.0 - extruder_offset.0,
            y: scale.unscale(point.y()) + origin.1 - extruder_offset.1,
        });
    }
    output.push(end);
    Ok(output)
}

pub(in crate::project_slice::gcode_emit) struct ExternalPathInput<'a> {
    pub(in crate::project_slice::gcode_emit) slices: &'a [crate::geometry::ExPolygon],
    pub(in crate::project_slice::gcode_emit) chunk_spacing: f32,
    pub(in crate::project_slice::gcode_emit) router_spacing: f32,
    pub(in crate::project_slice::gcode_emit) scaled_origin: Point,
    pub(super) ends: [Point; 2],
    pub(super) scale: crate::geometry::CoordinateScale,
    pub(super) max_detour: FloatOrPercent,
}

/// Verbatim port of the `travel_to` detour cap
/// (`AvoidCrossingPerimeters.cpp:1291-1302`): computes in scaled coord
/// units like upstream (`Polyline::length`); the mm branch uses
/// `scale_(v)` = `v / factor` (`libslic3r.h:134-139`), percent uses
/// `direct_length * 0.01 * value` — including the upstream quirk that
/// percent treats the number itself as the percentage ("10%" -> 10).
fn detour_cap_exceeded(
    path: &[crate::geometry::Point],
    start: crate::geometry::Point,
    end: crate::geometry::Point,
    opt: FloatOrPercent,
    factor: f64,
) -> bool {
    let direct = hypot_between(start, end);
    let cap = match opt {
        FloatOrPercent::Percent(value) if value.0 > 0.0 => direct * 0.01 * value.0,
        FloatOrPercent::Float(value) if value > 0.0 => value / factor,
        _ => return false,
    };
    let routed = path
        .windows(2)
        .map(|points| hypot_between(points[0], points[1]))
        .sum::<f64>();
    routed - direct > cap
}

fn hypot_between(a: crate::geometry::Point, b: crate::geometry::Point) -> f64 {
    ((a.x() - b.x()) as f64).hypot((a.y() - b.y()) as f64)
}

fn route_scaled(
    boundary: &boundary::Boundary,
    [start, end]: [Point; 2],
    router_spacing: f32,
    scale: crate::geometry::CoordinateScale,
    max_detour: FloatOrPercent,
) -> Result<Vec<Point>, SliceError> {
    let (mut path, _) = router::avoid_perimeters(boundary, start, end, router_spacing)
        .map_err(|error| SliceError::InvalidInput(format!("avoid-crossing routing: {error:?}")))?;
    if let Some(first) = path.first_mut() {
        *first = start;
    }
    if let Some(last) = path.last_mut() {
        *last = end;
    }
    if detour_cap_exceeded(&path, start, end, max_detour, scale.factor()) {
        path.truncate(1);
        path.push(end);
    }
    Ok(path)
}

fn external_path(
    cache: &mut Option<boundary::Boundary>,
    input: ExternalPathInput<'_>,
) -> Result<Option<Vec<Point>>, SliceError> {
    let [local_start, local_end] = input.ends;
    let origin = input.scaled_origin;
    let start = Point::new(local_start.x() + origin.x(), local_start.y() + origin.y());
    let end = Point::new(local_end.x() + origin.x(), local_end.y() + origin.y());
    let scale = input.scale;
    if cache
        .as_ref()
        .is_none_or(|b| !b.contains(start) || !b.contains(end))
    {
        *cache = match boundary::Boundary::build_external(
            input.slices,
            input.chunk_spacing,
            scale,
            [start, end],
        ) {
            Err(error) => {
                return Err(SliceError::InvalidInput(format!(
                    "avoid-crossing external boundary: {error:?}"
                )));
            }
            Ok(boundary::BuildResult::Unavailable | boundary::BuildResult::Empty) => None,
            Ok(boundary::BuildResult::Ready(external)) => Some(external),
        };
    }
    let Some(boundary) = cache.as_ref() else {
        return Ok(None);
    };
    let mut path = route_scaled(
        boundary,
        [start, end],
        input.router_spacing,
        scale,
        input.max_detour,
    )?;
    for point in &mut path {
        *point = Point::new(point.x() - origin.x(), point.y() - origin.y());
    }
    Ok(Some(path))
}

pub(in crate::project_slice::gcode_emit) fn route_origin_external(
    start: Point,
    end: Point,
    boundary: &crate::project_slice::gcode_emit::motion::state::OriginBoundary,
    scaled_origin: Point,
    max_detour: FloatOrPercent,
) -> Result<Vec<Point>, SliceError> {
    let mut cache = None;
    Ok(external_path(
        &mut cache,
        ExternalPathInput {
            slices: &boundary.slices,
            chunk_spacing: boundary.chunk_spacing,
            router_spacing: boundary.router_spacing,
            scaled_origin,
            ends: [start, end],
            scale: boundary.scale,
            max_detour,
        },
    )?
    .unwrap_or_else(|| vec![start, end]))
}
