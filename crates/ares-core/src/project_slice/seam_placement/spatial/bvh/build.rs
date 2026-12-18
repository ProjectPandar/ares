use super::{Bounds, BvhTriangle, Node, TriangleMesh, Vec3, sub, to_f64};

#[derive(Clone, Copy)]
struct Input {
    triangle: usize,
    bounds: Bounds,
    centroid: Vec3,
}

const LEAF_CAPACITY: usize = 4;

pub(super) fn build(mesh: &TriangleMesh) -> (Vec<Node>, Vec<BvhTriangle>) {
    let mut input = mesh
        .triangles
        .iter()
        .enumerate()
        .map(|(triangle, value)| Input {
            triangle,
            bounds: Bounds::from_triangle(mesh, triangle),
            centroid: value.centroid(),
        })
        .collect::<Vec<_>>();
    if input.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut nodes = Vec::with_capacity((input.len() / 2 + 2) * 2);
    let mut triangles = Vec::with_capacity(input.len());
    let right = input.len() - 1;
    let mut builder = Builder {
        mesh,
        nodes: &mut nodes,
        triangles: &mut triangles,
    };
    builder.build_recursive(&mut input, 0, right);
    (nodes, triangles)
}

struct Builder<'a> {
    mesh: &'a TriangleMesh,
    nodes: &'a mut Vec<Node>,
    triangles: &'a mut Vec<BvhTriangle>,
}

fn span_bounds(slice: &[Input]) -> Bounds {
    slice[1..]
        .iter()
        .fold(slice[0].bounds, |bounds, value| bounds.union(value.bounds))
}

fn split_dimension(bounds: Bounds) -> usize {
    let extent = bounds.max - bounds.min;
    if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    }
}

/// Orders up to 4 triangles identically to 1-triangle median splits so exact
/// distance ties break in the exact same leaf tree order.
fn order_leaf_exact(input: &mut [Input], left: usize, right: usize) {
    if left >= right {
        return;
    }
    let dimension = split_dimension(span_bounds(&input[left..=right]));
    let center = (left + right) / 2;
    partition(input, dimension, left, right, center);
    order_leaf_exact(input, left, center);
    order_leaf_exact(input, center + 1, right);
}

impl Builder<'_> {
    fn build_recursive(&mut self, input: &mut [Input], left: usize, right: usize) {
        let bounds = span_bounds(&input[left..=right]);
        let count = right - left + 1;
        if count <= LEAF_CAPACITY {
            order_leaf_exact(input, left, right);
            let start = self.triangles.len() as u32;
            self.triangles
                .extend(input[left..=right].iter().map(|item| {
                    let value = self.mesh.triangles[item.triangle];
                    let a = to_f64(value.vertices[0]);
                    BvhTriangle {
                        a,
                        edge_one: sub(to_f64(value.vertices[1]), a),
                        edge_two: sub(to_f64(value.vertices[2]), a),
                        triangle: item.triangle as u32,
                    }
                }));
            self.nodes.push(Node {
                bounds,
                offset: start,
                count: count as u32,
            });
            return;
        }
        let dimension = split_dimension(bounds);
        let center = (left + right) / 2;
        partition(input, dimension, left, right, center);
        let node_index = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            offset: 0,
            count: 0,
        });
        self.build_recursive(input, left, center);
        let right_child = self.nodes.len() as u32;
        self.nodes[node_index].offset = right_child;
        self.build_recursive(input, center + 1, right);
    }
}

fn partition(
    input: &mut [Input],
    dimension: usize,
    mut left: usize,
    mut right: usize,
    target: usize,
) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = input[left].centroid.axis(dimension);
        let mut center_value = input[center].centroid.axis(dimension);
        let mut right_value = input[right].centroid.axis(dimension);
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
        let mut first = left;
        let mut last = right - 1;
        input.swap(center, last);
        loop {
            first += 1;
            while input[first].centroid.axis(dimension) < pivot {
                first += 1;
            }
            last -= 1;
            while input[last].centroid.axis(dimension) > pivot && first < last {
                last -= 1;
            }
            if first >= last {
                break;
            }
            input.swap(first, last);
        }
        input.swap(first, right - 1);
        match target.cmp(&first) {
            std::cmp::Ordering::Less => right = first - 1,
            std::cmp::Ordering::Equal => break,
            std::cmp::Ordering::Greater => left = first + 1,
        }
    }
}
