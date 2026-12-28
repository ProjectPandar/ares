mod containment;
pub(in crate::project_slice::gcode_emit) use containment::ContainmentCache;

pub(super) fn uses_sloped_lift(z_hop_type: crate::ZHopType) -> bool {
    z_hop_type != crate::ZHopType::Normal
}

/// Evaluates retraction-skip exemptions lazily once `routed_length >= scaled_min`
/// (`GCode.cpp:7424-7425`, `:7528-7632`, `RetractWhenCrossingPerimeters.cpp:9-51`),
/// reusing `state.path_scratch.travel_points` without heap allocation.
pub(super) fn should_skip_retraction(
    state: &mut super::super::EmitState,
    geometry: super::super::LayerGeometry<'_>,
    (feature, current_is_perimeter): (&str, bool),
    [cursor, destination]: [crate::geometry::Point; 2],
    route: &[super::super::arc::Point],
) -> bool {
    if matches!(state.last_feature, Some("Outer wall" | "Overhang wall")) {
        return false;
    }
    let skip_infill = state.options.reduce_infill_retraction
        && state.options.has_sparse_infill
        && !current_is_perimeter
        && !geometry.internal_surfaces.is_empty()
        && {
            let mut pts = std::mem::take(&mut state.path_scratch.travel_points);
            fill_routed_travel(
                &mut pts,
                [cursor, destination],
                route,
                (geometry.scale, state.offset),
            );
            let travel_polyline = crate::geometry::Polyline::new(pts);
            let scaled_epsilon = geometry
                .scale
                .checked_scale(1.0e-4)
                .expect("SCALED_EPSILON fits in coord_t");
            let inside = state
                .path_scratch
                .containment_cache
                .inside_internal_surfaces(
                    geometry.internal_surfaces,
                    &travel_polyline,
                    scaled_epsilon,
                );
            let mut pts = travel_polyline.into_points();
            pts.clear();
            state.path_scratch.travel_points = pts;
            inside
        };
    if skip_infill {
        return true;
    }
    matches!(feature, "Support" | "Support transition")
        && geometry.support_islands.is_some_and(|islands| {
            if islands.islands.is_empty() && islands.tree_base.is_none_or(<[_]>::is_empty) {
                return false;
            }
            let mut pts = std::mem::take(&mut state.path_scratch.travel_points);
            let inside = inside_support_islands(
                (&mut pts, &mut state.path_scratch.containment_cache),
                islands,
                [cursor, destination],
                route,
                (geometry.scale, state.offset),
            );
            pts.clear();
            state.path_scratch.travel_points = pts;
            inside
        })
}

/// The routed travel polyline in coord_t (`GCode.cpp:7421-7424`): the detour
/// vertices recovered from their mm representation, ending at the scaled
/// destination itself. Detour vertices originate as integers and round-trip
/// through mm, so they recover via `checked_scale_rounded` the same way
/// `polyline_length_scaled` does (`start_travel/route.rs`).
fn fill_routed_travel(
    points: &mut Vec<crate::geometry::Point>,
    [origin, destination]: [crate::geometry::Point; 2],
    route: &[super::super::arc::Point],
    (scale, offset): (crate::geometry::CoordinateScale, (f64, f64)),
) {
    points.clear();
    if route.len() > 1 {
        points.reserve(route.len() + 1);
        points.push(origin);
        points.extend(route[..route.len() - 1].iter().map(|point| {
            crate::geometry::Point::new(
                scale
                    .checked_scale_rounded(point.x - offset.0)
                    .expect("avoid-crossing detour vertex stays in coord_t range"),
                scale
                    .checked_scale_rounded(point.y - offset.1)
                    .expect("avoid-crossing detour vertex stays in coord_t range"),
            )
        }));
        points.push(destination);
    } else {
        points.reserve(2);
        points.push(origin);
        points.push(destination);
    }
}

/// `GCode.cpp:7618-7632`: one support island or Tree base must contain the entire travel.
fn inside_support_islands(
    (pts, cache): (&mut Vec<crate::geometry::Point>, &mut ContainmentCache),
    areas: super::super::support::LayerAreas<'_>,
    [start, destination]: [crate::geometry::Point; 2],
    route: &[super::super::arc::Point],
    (scale, offset): (crate::geometry::CoordinateScale, (f64, f64)),
) -> bool {
    let point = |point: super::super::arc::Point| {
        crate::geometry::Point::new(
            ((point.x - offset.0) / scale.factor()).round() as i64,
            ((point.y - offset.1) / scale.factor()).round() as i64,
        )
    };
    pts.clear();
    pts.reserve(route.len().max(1) + 1);
    pts.push(start);
    if route.len() > 1 {
        pts.extend(route[..route.len() - 1].iter().copied().map(point));
    }
    pts.push(destination);
    let travel = crate::geometry::Polyline::new(std::mem::take(pts));
    let inside = cache.inside_support_areas(areas.islands, areas.tree_base, &travel);
    *pts = travel.into_points();
    inside
}
