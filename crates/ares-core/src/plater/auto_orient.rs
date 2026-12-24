//! `orientation::AutoOrienter` (`Orient.cpp:78-572`). The input mesh is borrowed;
//! selecting a rotation is separate from applying it to a project or instance.
mod candidates;
mod cooling;
mod mesh;
mod project;
pub(crate) use project::apply_cli_orientation;
pub use project::{auto_orient_instance, auto_orient_object};
mod score;
mod types;
use super::eigen::{euler_angles_210, rotation_from_two_vectors};
use crate::geometry::mesh_normals::dot;
use crate::{ProjectMesh, SliceError};
pub use types::{CoolingOrientation, OrientMesh, OrientParams, Orientation};

/// Raw `TriangleMesh*` constructor: source defaults, including ASCENT=-0.5.
pub fn auto_orient_mesh(mesh: &ProjectMesh) -> Result<Orientation, SliceError> {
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
            process(item.mesh, &params, item.cooling_direction)
        })
        .collect()
}

fn libstdcxx_sort(items: &mut [score::Scored]) {
    if items.is_empty() {
        return;
    }
    let depth = (usize::BITS - 1 - items.len().leading_zeros()) * 2;
    introsort_loop(items, depth);
    if items.len() > 16 {
        insertion_sort(&mut items[..16]);
        for index in 16..items.len() {
            unguarded_linear_insert(items, index);
        }
    } else {
        insertion_sort(items);
    }
}

fn introsort_loop(items: &mut [score::Scored], mut depth_limit: u32) {
    let mut slice = items;
    while slice.len() > 16 {
        if depth_limit == 0 {
            slice.sort_by(|left, right| left.score.total_cmp(&right.score));
            return;
        }
        depth_limit -= 1;
        let cut = unguarded_partition_pivot(slice);
        introsort_loop(&mut slice[cut..], depth_limit);
        slice = &mut slice[..cut];
    }
}

fn unguarded_partition_pivot(items: &mut [score::Scored]) -> usize {
    let mid = items.len() / 2;
    let last = items.len() - 1;
    move_median_to_first(items, 0, 1, mid, last);
    let pivot = items[0].score;
    let mut first = 1;
    let mut last = items.len();
    loop {
        while items[first].score < pivot {
            first += 1;
        }
        last -= 1;
        while pivot < items[last].score {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        items.swap(first, last);
        first += 1;
    }
}

fn move_median_to_first(items: &mut [score::Scored], result: usize, a: usize, b: usize, c: usize) {
    let cmp = |left: usize, right: usize| items[left].score < items[right].score;
    if cmp(a, b) {
        if cmp(b, c) {
            items.swap(result, b);
        } else if cmp(a, c) {
            items.swap(result, c);
        } else {
            items.swap(result, a);
        }
    } else if cmp(a, c) {
        items.swap(result, a);
    } else if cmp(b, c) {
        items.swap(result, c);
    } else {
        items.swap(result, b);
    }
}

fn insertion_sort(items: &mut [score::Scored]) {
    if items.is_empty() {
        return;
    }
    for index in 1..items.len() {
        if items[index].score < items[0].score {
            let value = items[index].clone();
            for position in (1..=index).rev() {
                items.swap(position, position - 1);
            }
            items[0] = value;
        } else {
            unguarded_linear_insert(items, index);
        }
    }
}

fn unguarded_linear_insert(items: &mut [score::Scored], index: usize) {
    let value = items[index].clone();
    let mut position = index;
    while position > 0 && value.score < items[position - 1].score {
        items.swap(position, position - 1);
        position -= 1;
    }
    items[position] = value;
}

fn native_results_order(results: &[score::Scored]) -> Vec<usize> {
    if results.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut bucket_count = 1usize;
    let mut next_resize = 0usize;
    for (index, result) in results.iter().enumerate() {
        if index + 1 > next_resize {
            let new_bucket_count = if next_resize == 0 {
                13
            } else {
                next_prime(bucket_count * 2)
            };
            let old: Vec<usize> = groups
                .iter()
                .flat_map(|(_, nodes)| nodes.iter().copied())
                .collect();
            groups.clear();
            for old_index in old {
                let bucket = (libstdc_vec_hash(results[old_index].direction)
                    % new_bucket_count as u64) as usize;
                insert_map_group(&mut groups, bucket, old_index);
            }
            bucket_count = new_bucket_count;
            next_resize = new_bucket_count;
        }
        let bucket = (libstdc_vec_hash(result.direction) % bucket_count as u64) as usize;
        insert_map_group(&mut groups, bucket, index);
    }
    let mut rank = vec![0usize; results.len()];
    let mut position = 0;
    for (_, nodes) in groups {
        for index in nodes {
            rank[index] = position;
            position += 1;
        }
    }
    rank
}

fn insert_map_group(groups: &mut Vec<(usize, Vec<usize>)>, bucket: usize, index: usize) {
    if let Some((_, nodes)) = groups.iter_mut().find(|(id, _)| *id == bucket) {
        nodes.insert(0, index);
    } else {
        groups.insert(0, (bucket, vec![index]));
    }
}

fn next_prime(mut value: usize) -> usize {
    loop {
        if (2..value)
            .take_while(|factor| factor * factor <= value)
            .all(|factor| !value.is_multiple_of(factor))
        {
            return value;
        }
        value += 1;
    }
}

fn libstdc_vec_hash(direction: [f32; 3]) -> u64 {
    let component = |value: f32| (value * 100. + 100.) as i64 as u64;
    component(direction[0])
        .wrapping_add(component(direction[1]).wrapping_mul(101))
        .wrapping_add(component(direction[2]).wrapping_mul(10221))
}

fn process(
    input: &ProjectMesh,
    params: &OrientParams,
    machine: Option<[f64; 3]>,
) -> Result<Orientation, SliceError> {
    let mesh = mesh::Mesh::new(input)?;
    let results: Vec<_> = candidates::directions(&mesh)
        .into_iter()
        .map(|direction| score::evaluate(&mesh, direction, params, machine.is_some()))
        .collect();
    let rank = native_results_order(&results);
    let mut ordered: Vec<Option<score::Scored>> = (0..results.len()).map(|_| None).collect();
    for (result, position) in results.into_iter().zip(rank) {
        ordered[position] = Some(result);
    }
    let mut results: Vec<score::Scored> = ordered
        .into_iter()
        .map(|result| result.expect("native map order"))
        .collect();
    libstdcxx_sort(&mut results);
    let mut best = 0;
    for i in 1..results.len() - 1 {
        if f64::from((results[i].score - results[0].score).abs()) < 1e-4
            && f64::from((dot(results[0].direction, [0., 0., 1.]) - 1.).abs()) > 1e-4
        {
            if f64::from((dot(results[i].direction, [0., 0., 1.]) - 1.).abs()) < 1e-8 {
                best = i;
                break;
            }
        } else {
            break;
        }
    }
    let selected = results.swap_remove(best);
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
    Ok(Orientation {
        direction,
        axis,
        angle,
        rotation_matrix,
        euler_angles,
        cooling,
    })
}
