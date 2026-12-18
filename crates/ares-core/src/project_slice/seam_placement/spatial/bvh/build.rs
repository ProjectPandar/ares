use super::{Bounds, BvhTriangle, Node, TriangleMesh, Vec3};

#[derive(Clone, Copy)]
struct Input {
    triangle: usize,
    bounds: Bounds,
    centroid: Vec3,
}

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
    let mut nodes = Vec::with_capacity(input.len() * 2 - 1);
    let mut triangles = Vec::with_capacity(input.len());
    let mut builder = Builder {
        mesh,
        nodes: &mut nodes,
        triangles: &mut triangles,
    };
    let right = input.len() - 1;
    builder.build_recursive(&mut input, 0, right);
    (nodes, triangles)
}

struct Builder<'a> {
    mesh: &'a TriangleMesh,
    nodes: &'a mut Vec<Node>,
    triangles: &'a mut Vec<BvhTriangle>,
}

impl Builder<'_> {
    fn build_recursive(&mut self, input: &mut [Input], left: usize, right: usize) -> usize {
        let node_index = self.nodes.len();
        if left == right {
            let item = input[left];
            let start = self.triangles.len();
            let value = self.mesh.triangles[item.triangle];
            self.triangles.push(BvhTriangle {
                vertices: value.vertices,
                triangle: item.triangle,
            });
            self.nodes.push(Node {
                bounds: item.bounds,
                offset: start,
                count: 1,
            });
            return node_index;
        }
        let bounds = input[left + 1..=right]
            .iter()
            .fold(input[left].bounds, |bounds, value| {
                bounds.union(value.bounds)
            });
        let extent = bounds.max - bounds.min;
        let dimension = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        let center = (left + right) / 2;
        partition(input, dimension, left, right, center);
        self.nodes.push(Node {
            bounds,
            offset: 0,
            count: 0,
        });
        self.build_recursive(input, left, center);
        let right_child = self.build_recursive(input, center + 1, right);
        self.nodes[node_index].offset = right_child;
        node_index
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
