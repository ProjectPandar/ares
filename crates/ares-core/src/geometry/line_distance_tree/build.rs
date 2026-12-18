use crate::geometry::{Line, Point};

use super::{Bounds, Node, NodeKind};

#[derive(Clone, Copy)]
struct Input {
    index: u32,
    bounds: Bounds,
    centroid: Point,
}

pub(super) fn build(lines: &[Line]) -> Vec<Node> {
    if lines.is_empty() {
        return Vec::new();
    }
    assert!(lines.len() < (u32::MAX / 2) as usize);
    let mut input = Vec::with_capacity(lines.len());
    let first_bounds = line_bounds(lines[0]);
    let mut min_x = first_bounds.min.x();
    let mut min_y = first_bounds.min.y();
    let mut max_x = first_bounds.max.x();
    let mut max_y = first_bounds.max.y();
    input.push(Input {
        index: 0,
        bounds: first_bounds,
        centroid: line_centroid(lines[0]),
    });
    for (index, &line) in lines.iter().enumerate().skip(1) {
        let bounds = line_bounds(line);
        min_x = min_x.min(bounds.min.x());
        min_y = min_y.min(bounds.min.y());
        max_x = max_x.max(bounds.max.x());
        max_y = max_y.max(bounds.max.y());
        input.push(Input {
            index: index as u32,
            bounds,
            centroid: line_centroid(line),
        });
    }
    let root_bounds = Bounds {
        min: Point::new(min_x, min_y),
        max: Point::new(max_x, max_y),
    };
    let mut nodes = Vec::with_capacity(input.len() * 2 - 1);
    let right = input.len() - 1;
    build_recursive(&mut input, &mut nodes, 0, right, root_bounds);
    nodes
}

fn build_recursive(
    input: &mut [Input],
    nodes: &mut Vec<Node>,
    left: usize,
    right: usize,
    bounds: Bounds,
) {
    if left == right {
        nodes.push(Node {
            kind: NodeKind::Leaf(input[left].index),
            bounds,
        });
        return;
    }

    let x_span = i128::from(bounds.max.x()) - i128::from(bounds.min.x());
    let y_span = i128::from(bounds.max.y()) - i128::from(bounds.min.y());
    let dimension = usize::from(y_span > x_span);
    let center = (left + right) / 2;
    partition_input(input, dimension, left, right, center);
    let node_index = nodes.len();
    nodes.push(Node {
        kind: NodeKind::Inner(0),
        bounds,
    });
    let left_bounds = range_bounds(input, left, center);
    build_recursive(input, nodes, left, center, left_bounds);
    let right_child = nodes.len() as u32;
    nodes[node_index].kind = NodeKind::Inner(right_child);
    let right_bounds = range_bounds(input, center + 1, right);
    build_recursive(input, nodes, center + 1, right, right_bounds);
}

fn partition_input(
    input: &mut [Input],
    dimension: usize,
    mut left: usize,
    mut right: usize,
    k: usize,
) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = coordinate(input[left].centroid, dimension);
        let mut center_value = coordinate(input[center].centroid, dimension);
        let mut right_value = coordinate(input[right].centroid, dimension);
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
            while coordinate(input[i].centroid, dimension) < pivot {
                i += 1;
            }
            j -= 1;
            while coordinate(input[j].centroid, dimension) > pivot && i < j {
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

fn range_bounds(input: &[Input], left: usize, right: usize) -> Bounds {
    let first = input[left].bounds;
    let mut min_x = first.min.x();
    let mut min_y = first.min.y();
    let mut max_x = first.max.x();
    let mut max_y = first.max.y();
    for item in &input[left + 1..=right] {
        min_x = min_x.min(item.bounds.min.x());
        min_y = min_y.min(item.bounds.min.y());
        max_x = max_x.max(item.bounds.max.x());
        max_y = max_y.max(item.bounds.max.y());
    }
    Bounds {
        min: Point::new(min_x, min_y),
        max: Point::new(max_x, max_y),
    }
}

fn line_bounds(line: Line) -> Bounds {
    Bounds {
        min: Point::new(line.a.x().min(line.b.x()), line.a.y().min(line.b.y())),
        max: Point::new(line.a.x().max(line.b.x()), line.a.y().max(line.b.y())),
    }
}

fn line_centroid(line: Line) -> Point {
    Point::new(
        midpoint(line.a.x(), line.b.x()),
        midpoint(line.a.y(), line.b.y()),
    )
}

fn midpoint(left: i64, right: i64) -> i64 {
    ((i128::from(left) + i128::from(right)) as f64 * 0.5) as i64
}

fn coordinate(point: Point, dimension: usize) -> i64 {
    if dimension == 0 { point.x() } else { point.y() }
}
