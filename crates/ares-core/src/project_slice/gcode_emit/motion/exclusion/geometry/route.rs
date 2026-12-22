//! `ExclusionVolumeTravelAvoidance::route` loop and obstacle detours
//! (`ExclusionVolumeTravelAvoidance.cpp:539-720`).

mod detour;

use super::predicate;
use crate::geometry::{ExPolygon, Point};

const MAX_REROUTE_ITERATIONS: usize = 16;

pub(super) enum Failure {
    DetourFailed,
    FinalPathInvalid,
    IterationLimit,
}

impl Failure {
    pub(super) fn detail(self) -> &'static str {
        match self {
            Self::DetourFailed => "DetourFailed",
            Self::FinalPathInvalid => "FinalPathInvalid",
            Self::IterationLimit => "IterationLimit",
        }
    }
}

pub(super) enum Outcome {
    Unchanged,
    Rerouted(Vec<Point>),
    Failed(Failure),
}

pub(super) struct RouteRequest<'a> {
    pub(super) travel: &'a [Point],
    pub(super) active: &'a [ExPolygon],
    pub(super) valid_bed: &'a [ExPolygon],
    pub(super) start_obstacles: Option<&'a [ExPolygon]>,
    pub(super) end_obstacles: Option<&'a [ExPolygon]>,
    pub(super) boundary_epsilon: f64,
}

pub(super) fn reroute(request: RouteRequest<'_>) -> Outcome {
    let RouteRequest {
        travel,
        active,
        valid_bed,
        start_obstacles,
        end_obstacles,
        boundary_epsilon,
    } = request;
    if travel.len() < 2 {
        return Outcome::Unchanged;
    }
    let start = travel[0];
    let end = travel[travel.len() - 1];
    if start_obstacles.is_some_and(|obstacles| {
        predicate::point_in_expolygons_interior(obstacles, start, boundary_epsilon)
    }) || end_obstacles.is_some_and(|obstacles| {
        predicate::point_in_expolygons_interior(obstacles, end, boundary_epsilon)
    }) {
        return Outcome::Unchanged;
    }
    let needs_reroute = travel.windows(2).any(|pair| {
        predicate::segment_enters_expolygons_interior(pair[0], pair[1], active, boundary_epsilon)
    });
    if !needs_reroute {
        return Outcome::Unchanged;
    }
    let start_outside_bed =
        !valid_bed.is_empty() && !predicate::point_in_expolygons(valid_bed, start, true);
    let end_outside_bed =
        !valid_bed.is_empty() && !predicate::point_in_expolygons(valid_bed, end, true);
    let mut path = travel.to_vec();
    let mut rerouted = false;
    for _ in 0..MAX_REROUTE_ITERATIONS {
        let mut changed = false;
        let mut segment_idx = 0;
        while segment_idx + 1 < path.len() {
            let a = path[segment_idx];
            let b = path[segment_idx + 1];
            let allow_a_outside = start_outside_bed && segment_idx == 0;
            let allow_b_outside = end_outside_bed && segment_idx + 2 == path.len();
            if !predicate::routed_polyline_inside_bed(
                &[a, b],
                valid_bed,
                allow_a_outside,
                allow_b_outside,
            ) {
                return Outcome::Unchanged;
            }
            let Some(obstacle_idx) =
                detour::first_intersected_obstacle(a, b, active, boundary_epsilon)
            else {
                segment_idx += 1;
                continue;
            };
            let detour_context = detour::DetourContext {
                obstacles: active,
                valid_bed,
                allow_start_outside: allow_a_outside,
                allow_end_outside: allow_b_outside,
                epsilon: boundary_epsilon,
            };
            let Some(replacement) =
                detour::detour_around_obstacle(a, b, &active[obstacle_idx], &detour_context)
            else {
                return Outcome::Failed(Failure::DetourFailed);
            };
            if detour::replacement_matches_original_segment(&replacement, a, b, boundary_epsilon) {
                segment_idx += 1;
                continue;
            }
            path = detour::replace_segment(&path, segment_idx, &replacement);
            changed = true;
            rerouted = true;
            break;
        }
        if !changed {
            let path = detour::simplify_path(&path, active, valid_bed, boundary_epsilon);
            if !predicate::routed_polyline_inside_bed(
                &path,
                valid_bed,
                start_outside_bed,
                end_outside_bed,
            ) || detour::polyline_intersects_obstacles(&path, active, boundary_epsilon)
            {
                return Outcome::Failed(Failure::FinalPathInvalid);
            }
            return if rerouted {
                Outcome::Rerouted(path)
            } else {
                Outcome::Unchanged
            };
        }
    }
    Outcome::Failed(Failure::IterationLimit)
}
