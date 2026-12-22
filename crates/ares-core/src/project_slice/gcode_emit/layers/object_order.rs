//! `ShortestPath.cpp:2015-2041`: instance centers are reversible point segments.

use crate::project_slice::perimeters::classic::shortest_path::chain_segments_constrained_with_optional_start;

/// ShortestPath.cpp:2533–2555, reached from default by-layer GCode.cpp:3683.
pub(super) fn reference_order(
    centers: &[(i64, i64)],
    scale: crate::geometry::CoordinateScale,
) -> Vec<usize> {
    let points = to_points(centers);
    crate::geometry::chain_points_with_postprocessing(&points, None, scale)
}

/// OrderingStrategies.cpp:445–448, reached from by-layer GCode.cpp:3685.
pub(super) fn snake_order(centers: &[(i64, i64)]) -> Vec<usize> {
    let points = to_points(centers);
    crate::geometry::chain_instances_snake(&points, None)
}

/// OrderingStrategies.cpp:492–495, reached from by-layer GCode.cpp:3687.
pub(super) fn best_of_order(
    centers: &[(i64, i64)],
    scale: crate::geometry::CoordinateScale,
) -> Vec<usize> {
    let points = to_points(centers);
    crate::geometry::chain_instances_best_of(&points, None, scale)
}

fn to_points(centers: &[(i64, i64)]) -> Vec<crate::geometry::Point> {
    centers
        .iter()
        .map(|&(x, y)| crate::geometry::Point::new(x, y))
        .collect()
}

pub(super) fn chain_instance_order(centers: &[(i64, i64)], start_near: (i64, i64)) -> Vec<usize> {
    chain(centers, Some(start_near))
}

/// `GCode.cpp:3313-3339::sort_object_instances_by_model_order` reduce.
///
/// With `init_order` the function numbers every `ModelInstance` by its position
/// in the model object list and each object's instance list (`:3315-3323`),
/// sorts the `PrintObject` pairs by that unique key (`:3326-3331`), and renumbers
/// this print's instances `1..N` (`:3332-3337`). Rotated copies of one object
/// live in separate `PrintObject`s ordered by transformation, so the model
/// instance list position, not traversal order, breaks same-object ties.
/// `lower_bound` collects against the sorted pair array (`:5641-5685`) and the
/// result order is exactly `(model object index, source instance index)`.
pub(super) fn model_order_with_purge(
    model_indices: &[usize],
    source_instances: &[usize],
    purge_source: Option<usize>,
) -> Vec<usize> {
    let mut order = (0..model_indices.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| {
        (
            purge_source.is_some_and(|source| model_indices[index] != source),
            model_indices[index],
            source_instances[index],
        )
    });
    order
}

pub(in crate::project_slice::gcode_emit) fn chain_without_start(
    centers: &[(i64, i64)],
) -> Vec<usize> {
    chain(centers, None)
}

fn chain(centers: &[(i64, i64)], start_near: Option<(i64, i64)>) -> Vec<usize> {
    let endpoints = centers
        .iter()
        .map(|&(x, y)| [[x, y]; 2])
        .collect::<Vec<_>>();
    chain_segments_constrained_with_optional_start(
        &endpoints,
        start_near.map(|(x, y)| [x, y]),
        &vec![true; centers.len()],
    )
    .into_iter()
    .map(|(index, _)| index)
    .collect()
}
