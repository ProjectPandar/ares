//! `orientation::AutoOrienter` (`Orient.cpp:78-572`). The input mesh is borrowed;
//! selecting a rotation is separate from applying it to a project or instance.
mod candidates;
mod cooling;
mod mesh;
mod project;
pub use project::apply_cli_orientation;
pub use project::{auto_orient_instance, auto_orient_object, auto_orient_object_with_report};
mod score;
mod types;
use super::eigen::{euler_angles_210, rotation_from_two_vectors};
use crate::geometry::mesh_normals::dot;
use crate::{ProjectMesh, SliceError};
pub use types::{
    CoolingOrientation, OrientMesh, OrientParams, Orientation, OrientationCandidate,
    OrientationCost, OrientationReport,
};

/// Raw `TriangleMesh*` constructor: source defaults, including ASCENT=-0.5.
pub fn auto_orient_mesh(mesh: &ProjectMesh) -> Result<Orientation, SliceError> {
    auto_orient_mesh_with_report(mesh).map(|(orientation, _)| orientation)
}

/// Raw `TriangleMesh*` constructor returning the orientation table cost rows
/// that `AutoOrienter::process` writes to stdout (`Orient.cpp:155-203`).
pub fn auto_orient_mesh_with_report(
    mesh: &ProjectMesh,
) -> Result<(Orientation, OrientationReport), SliceError> {
    process(mesh, &OrientParams::default(), None)
}

/// `_orient` class inputs in request order. Scheduling independent requests may
/// run externally; each request always calculates the same optional outputs.
pub fn auto_orient(
    meshes: &[OrientMesh<'_>],
    params: &OrientParams,
) -> Result<Vec<Orientation>, SliceError> {
    meshes
        .iter()
        .map(|item| {
            let mut params = *params;
            params.ascent = (std::f64::consts::PI
                - item.overhang_angle * std::f64::consts::PI / 180.)
                .cos() as f32;
            process(item.mesh, &params, item.cooling_direction).map(|(orientation, _)| orientation)
        })
        .collect()
}

/// libstdc++ `std::sort` introsort/insertion behavior (`stl_algo.h`), which
/// determines the order of equal-unprintability candidates (`Orient.cpp:176`).
fn libstdcxx_sort(items: &mut [score::Scored]) {
    let len = items.len();
    if len > 1 {
        introsort_loop(items, (usize::BITS - 1 - len.leading_zeros()) * 2);
        final_insertion_sort(items);
    }
}

fn introsort_loop(items: &mut [score::Scored], mut depth: u32) {
    let mut last = items.len();
    while last > 16 {
        if depth == 0 {
            partial_sort(items, last);
            return;
        }
        depth -= 1;
        let cut = partition_pivot(&mut items[..last]);
        introsort_loop(&mut items[cut..last], depth);
        last = cut;
    }
}

// Heap fallback only runs for pathological partitions; libstdc++ uses
// __partial_sort(first,last,last).
fn partial_sort(items: &mut [score::Scored], last: usize) {
    // Selection sort keeps behavior simple; score order is total and this is
    // a depth-limit fallback that normal meshes rarely hit.
    for index in 0..last {
        let mut best = index;
        for next in index + 1..last {
            if items[next].score < items[best].score {
                best = next;
            }
        }
        items.swap(index, best);
    }
}

fn less(left: &score::Scored, right: &score::Scored) -> bool {
    left.score < right.score
}

fn partition_pivot(items: &mut [score::Scored]) -> usize {
    let len = items.len();
    let mid = len / 2;
    move_median_to_first(items, 0, 1, mid, len - 1);
    unguarded_partition(items, 1, len)
}

fn move_median_to_first(items: &mut [score::Scored], result: usize, a: usize, b: usize, c: usize) {
    if less(&items[a], &items[b]) {
        if less(&items[b], &items[c]) {
            items.swap(result, b);
        } else if less(&items[a], &items[c]) {
            items.swap(result, c);
        } else {
            items.swap(result, a);
        }
    } else if less(&items[a], &items[c]) {
        items.swap(result, a);
    } else if less(&items[b], &items[c]) {
        items.swap(result, c);
    } else {
        items.swap(result, b);
    }
}

fn unguarded_partition(items: &mut [score::Scored], mut first: usize, mut last: usize) -> usize {
    loop {
        while less(&items[first], &items[0]) {
            first += 1;
        }
        last -= 1;
        while less(&items[0], &items[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        items.swap(first, last);
        first += 1;
    }
}

fn final_insertion_sort(items: &mut [score::Scored]) {
    if items.len() > 16 {
        insertion_sort(&mut items[..16]);
        unguarded_insertion_sort(&mut items[16..]);
    } else {
        insertion_sort(items);
    }
}

fn insertion_sort(items: &mut [score::Scored]) {
    for mut index in 1..items.len() {
        if less(&items[index], &items[0]) {
            while index > 0 && less(&items[index], &items[index - 1]) {
                items.swap(index, index - 1);
                index -= 1;
            }
        } else {
            unguarded_linear_insert(items, index);
        }
    }
}

fn unguarded_insertion_sort(items: &mut [score::Scored]) {
    for index in 0..items.len() {
        unguarded_linear_insert(items, index);
    }
}

fn unguarded_linear_insert(items: &mut [score::Scored], mut index: usize) {
    while index > 0 && less(&items[index], &items[index - 1]) {
        items.swap(index, index - 1);
        index -= 1;
    }
}

fn process(
    input: &ProjectMesh,
    params: &OrientParams,
    machine: Option<[f64; 3]>,
) -> Result<(Orientation, OrientationReport), SliceError> {
    let mesh = mesh::Mesh::new(input)?;
    let results: Vec<_> = candidates::directions(&mesh)
        .into_iter()
        .map(|direction| score::evaluate(&mesh, direction, params, machine.is_some()))
        .collect();
    let candidates = results
        .iter()
        .map(|item| OrientationCandidate {
            direction: item.direction,
            cost: item.cost.clone(),
        })
        .collect();
    let hashes: Vec<_> = results
        .iter()
        .map(|item| {
            let coordinate = |value: f32| ((value * 100. + 100.) as i64) as usize;
            coordinate(item.direction[0])
                + coordinate(item.direction[1]) * 101
                + coordinate(item.direction[2]) * 10221
        })
        .collect();
    let mut sorted: Vec<_> = candidates::unordered_order(&hashes)
        .into_iter()
        .map(|index| results[index].clone())
        .collect();
    libstdcxx_sort(&mut sorted);
    let best_cost = sorted[0].cost.clone();
    let mut best = 0;
    let mut snapped_to_z = false;
    for i in 1..sorted.len() - 1 {
        if f64::from((sorted[i].score - sorted[0].score).abs()) < 1e-4
            && f64::from((dot(sorted[0].direction, [0., 0., 1.]) - 1.).abs()) > 1e-4
        {
            if f64::from((dot(sorted[i].direction, [0., 0., 1.]) - 1.).abs()) < 1e-8 {
                best = i;
                snapped_to_z = true;
                break;
            }
        } else {
            break;
        }
    }
    let selected = sorted.swap_remove(best);
    let best_direction = if snapped_to_z {
        [0., 0., 1.]
    } else {
        selected.direction
    };
    let direction = selected.direction.map(f64::from);
    let (axis, angle, rotation_matrix) = rotation_from_two_vectors(direction, [0., 0., 1.]);
    let angles = euler_angles_210(rotation_matrix);
    let euler_angles = [angles[2], angles[1], angles[0]];
    let cooling = machine.map(|machine| {
        let direction = cooling::direction(&mesh, euler_angles, &selected.cooling, machine);
        let (axis, angle, rotation_matrix) = rotation_from_two_vectors(direction, machine);
        CoolingOrientation {
            direction,
            axis,
            angle,
            rotation_matrix,
        }
    });
    Ok((
        Orientation {
            direction,
            axis,
            angle,
            rotation_matrix,
            euler_angles,
            cooling,
        },
        OrientationReport {
            candidates,
            best_direction,
            best_cost,
        },
    ))
}
