//! AABBTreeIndirect.hpp: serial Tree over target faces for `remap_painting`.

use super::super::Vector;

pub(super) const UNUSED: usize = usize::MAX;
pub(super) const INNER: usize = usize::MAX - 1;
pub(super) type Aabb = [Vector; 2];

#[derive(Clone, Copy)]
pub(super) struct Node {
    index: usize,
    bounds: Aabb,
}

#[derive(Clone, Copy)]
struct Input {
    index: usize,
    bounds: Aabb,
    centroid: Vector,
}

fn triangle_bounds(a: Vector, b: Vector, c: Vector) -> Aabb {
    [
        std::array::from_fn(|axis| a[axis].min(b[axis]).min(c[axis])),
        std::array::from_fn(|axis| a[axis].max(b[axis]).max(c[axis])),
    ]
}

pub(super) fn build_tree(vertices: &[Vector], faces: &[[u32; 3]]) -> Vec<Node> {
    let mut input = faces
        .iter()
        .enumerate()
        .map(|(index, face)| {
            let [a, b, c] = face.map(|vertex| vertices[vertex as usize]);
            Input {
                index,
                bounds: triangle_bounds(a, b, c),
                centroid: std::array::from_fn(|axis| {
                    (a[axis] + b[axis] + c[axis]) * (1.0_f32 / 3.0)
                }),
            }
        })
        .collect::<Vec<_>>();
    if input.is_empty() {
        return Vec::new();
    }
    let mut nodes = vec![
        Node {
            index: UNUSED,
            bounds: [[0.0; 3]; 2],
        };
        input.len().next_power_of_two() * 2 - 1
    ];
    let last = input.len() - 1;
    build_recursive(&mut input, &mut nodes, 0, 0, last);
    nodes
}

fn build_recursive(
    input: &mut [Input],
    nodes: &mut [Node],
    node: usize,
    left: usize,
    right: usize,
) {
    if left == right {
        nodes[node] = Node {
            index: input[left].index,
            bounds: input[left].bounds,
        };
        return;
    }
    let mut bounds = input[left].bounds;
    for entry in &input[left + 1..=right] {
        let [minimum, maximum] = &mut bounds;
        for (axis, (minimum, maximum)) in minimum.iter_mut().zip(maximum).enumerate() {
            *minimum = minimum.min(entry.bounds[0][axis]);
            *maximum = maximum.max(entry.bounds[1][axis]);
        }
    }
    let mut dimension = 0;
    for axis in 1..3 {
        if bounds[1][axis] - bounds[0][axis] > bounds[1][dimension] - bounds[0][dimension] {
            dimension = axis;
        }
    }
    let center = (left + right) / 2;
    partition(input, dimension, left, right, center);
    nodes[node] = Node {
        index: INNER,
        bounds,
    };
    build_recursive(input, nodes, node * 2 + 1, left, center);
    build_recursive(input, nodes, node * 2 + 2, center + 1, right);
}

fn partition(input: &mut [Input], dimension: usize, mut left: usize, mut right: usize, k: usize) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = input[left].centroid[dimension];
        let mut center_value = input[center].centroid[dimension];
        let mut right_value = input[right].centroid[dimension];
        if left_value > center_value {
            input.swap(left, center);
            std::mem::swap(&mut left_value, &mut center_value);
        }
        if left_value > right_value {
            input.swap(left, right);
            right_value = left_value;
        }
        if center_value > right_value {
            input.swap(center, right);
            center_value = right_value;
        }
        let pivot = center_value;
        if right <= left + 2 {
            break;
        }
        let mut i = left;
        let mut j = right - 1;
        input.swap(center, j);
        loop {
            i += 1;
            while input[i].centroid[dimension] < pivot {
                i += 1;
            }
            j -= 1;
            while input[j].centroid[dimension] > pivot && i < j {
                j -= 1;
            }
            if i >= j {
                break;
            }
            input.swap(i, j);
        }
        input.swap(i, right - 1);
        if k < i {
            right = i - 1;
        } else if k == i {
            break;
        } else {
            left = i + 1;
        }
    }
}

pub(super) fn triangle_bounds_for(a: Vector, b: Vector, c: Vector) -> Aabb {
    triangle_bounds(a, b, c)
}

fn intersects(a: &Aabb, b: &Aabb) -> bool {
    (0..3).all(|axis| a[0][axis] <= b[1][axis] && b[0][axis] <= a[1][axis])
}

pub(super) fn traverse(nodes: &[Node], query: &Aabb, mut callback: impl FnMut(usize)) {
    if !nodes.is_empty() {
        traverse_recursive(nodes, 0, query, &mut callback);
    }
}

fn traverse_recursive(
    nodes: &[Node],
    index: usize,
    query: &Aabb,
    callback: &mut impl FnMut(usize),
) {
    let node = nodes[index];
    if node.index == UNUSED || !intersects(query, &node.bounds) {
        return;
    }
    if node.index == INNER {
        traverse_recursive(nodes, index * 2 + 1, query, callback);
        traverse_recursive(nodes, index * 2 + 2, query, callback);
    } else {
        callback(node.index);
    }
}
