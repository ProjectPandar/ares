//! TriangleSelector.cpp's seed fill (v2.5.0 `40ecc66f7`): `select_unsplit_triangle` (:257-298),
//! `bucket_fill_select_triangles` (:547-618), `seed_fill_apply_on_triangles` (:2076-2087) with
//! `remove_useless_children` (:1236-1272), and `serialize` (:1717-1800).

use super::{Selector, Triangle, normalized};
use crate::project::facets_annotation::{FacetsAnnotation, push_state};
use std::collections::VecDeque;

/// libslic3r.h `EPSILON`.
const EPSILON: f64 = 1e-4;

type Neighbors = [Option<usize>; 3];

/// `is_point_inside_triangle` (:251-255) through `Barycentric::calc` (:228-244).
pub(super) fn inside(point: [f32; 3], [p1, p2, p3]: [[f32; 3]; 3]) -> bool {
    let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<f32, 3, _>(|axis| a[axis] - b[axis]);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [e0, e1, e2] = [sub(p2, p1), sub(p3, p1), sub(point, p1)];
    let (d00, d01, d11) = (dot(e0, e0), dot(e0, e1), dot(e1, e1));
    let (d20, d21) = (dot(e2, e0), dot(e2, e1));
    let denom = d00 * d11 - d01 * d01;
    let v = (d11 * d20 - d01 * d21) / denom;
    let w = (d00 * d21 - d01 * d20) / denom;
    [1. - v - w, v, w]
        .iter()
        .all(|&coordinate| (0. ..=1.).contains(&coordinate))
}

/// `its_face_normal` (`TriangleMesh.hpp:349-352`): the unit normal of a mesh triangle.
fn normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let u = std::array::from_fn::<f32, 3, _>(|axis| b[axis] - a[axis]);
    let v = std::array::from_fn::<f32, 3, _>(|axis| c[axis] - a[axis]);
    normalized([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ])
}

impl Selector {
    fn corners(&self, triangle: Triangle) -> [[f32; 3]; 3] {
        triangle
            .vertices
            .map(|vertex| self.vertices[vertex as usize])
    }

    /// `select_unsplit_triangle`: the leaf of mesh triangle `root` holding `hit`.
    fn select_unsplit_triangle(&self, hit: [f32; 3], root: usize) -> Option<usize> {
        let mut index = root;
        loop {
            let triangle = self.triangles[index];
            if triangle.splits() == 0 {
                return inside(hit, self.corners(triangle)).then_some(index);
            }
            index = triangle.children[..=triangle.splits()]
                .iter()
                .copied()
                .find(|&child| inside(hit, self.corners(self.triangles[child])))?;
        }
    }

    /// `child_neighbors_propagated` (:898-963): a child's missing neighbours from its parent's propagated ones.
    fn child_neighbors_propagated(
        triangle: Triangle,
        propagated: Neighbors,
        child: usize,
        mut out: Neighbors,
    ) -> Neighbors {
        let i = triangle.special();
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let replacements: &[(usize, usize)] = match (triangle.splits(), child) {
            (1, 0) => &[(0, i), (1, j)],
            (1, _) => &[(0, j), (1, k)],
            (2, 0) => &[(0, i), (2, k)],
            (2, 1) => &[(0, i)],
            (2, _) => &[(0, j), (1, k)],
            (3, 0) => &[(0, 0), (2, 2)],
            (3, 1) => &[(0, 0), (1, 1)],
            (3, 2) => &[(0, 1), (1, 2)],
            _ => &[],
        };
        for &(slot, from) in replacements {
            out[slot] = out[slot].or(propagated[from]);
        }
        out
    }

    /// `precompute_all_neighbors` (:442-485), with each triangle's source mesh triangle.
    pub(super) fn all_neighbors(&self) -> (Vec<Neighbors>, Vec<Neighbors>, Vec<usize>) {
        let count = self.triangles.len();
        let mut neighbors = vec![[None; 3]; count];
        let mut propagated = vec![[None; 3]; count];
        let mut source = vec![0; count];
        let mut stack: Vec<_> = (self.face_neighbors.iter().enumerate())
            .map(|(root, &adjacent)| (root, root, adjacent, adjacent))
            .collect();
        while let Some((index, root, own, inherited)) = stack.pop() {
            neighbors[index] = own;
            propagated[index] = inherited;
            source[index] = root;
            let triangle = self.triangles[index];
            let children = if triangle.splits() == 0 {
                0..0
            } else {
                0..triangle.splits() + 1
            };
            stack.extend(children.map(|child| {
                let child_own = self.child_neighbors(triangle, own, child);
                let child_inherited =
                    Self::child_neighbors_propagated(triangle, inherited, child, child_own);
                (triangle.children[child], root, child_own, child_inherited)
            }));
        }
        (neighbors, propagated, source)
    }

    /// `triangle_subtriangles` (:701-727): the children of `triangle` on its edge `a`-`b`.
    fn subtriangles(triangle: Triangle, a: u32) -> [Option<usize>; 2] {
        let edge = triangle.vertices.iter().position(|&v| v == a).unwrap();
        let special = triangle.special();
        let child = |index: usize| Some(triangle.children[index]);
        match triangle.splits() {
            0 => [None, None],
            1 if edge == (special + 1) % 3 => [child(0), child(1)],
            1 => [child(usize::from(edge != special)), None],
            2 if edge == (special + 1) % 3 => [child(2), None],
            2 if edge == special => [child(0), child(1)],
            2 => [child(2), child(0)],
            _ => [child(edge), child((edge + 1) % 3)],
        }
    }

    /// `append_touching_subtriangles` (:487-508): the leaves of `neighbor` along its whole edge `a`-`b`.
    pub(super) fn append_touching(
        &self,
        neighbor: Option<usize>,
        (a, b): (u32, u32),
        out: &mut Vec<usize>,
    ) {
        let Some(index) = neighbor else {
            return;
        };
        let [first, second] = Self::subtriangles(self.triangles[index], a);
        let midpoint = self.midpoint(neighbor, a, b);
        for (child, second_half) in [(first, false), (second, true)] {
            let Some(child) = child else {
                continue;
            };
            if self.triangles[child].splits() == 0 {
                out.push(child);
            } else {
                let edge = match (midpoint, second_half) {
                    (Some(m), false) => (a, m),
                    (Some(m), true) => (m, b),
                    (None, _) => (a, b),
                };
                self.append_touching(Some(child), edge, out);
            }
        }
    }

    /// `bucket_fill_select_triangles` from the leaf under `hit` on mesh triangle `root`, propagating with a fill
    /// angle; the clipping plane is off.
    fn bucket_fill_select(&self, (root, hit): (usize, [f32; 3]), fill: Option<f32>) -> Vec<bool> {
        let mut selected = vec![false; self.triangles.len()];
        let Some(start) = self.select_unsplit_triangle(hit, root) else {
            return selected;
        };
        let Some(angle) = fill else {
            selected[start] = true;
            return selected;
        };
        let limit = f64::from(crate::scalar_math::sincosf::cos(
            std::f32::consts::PI * angle / 180.0_f32,
        )) - EPSILON;
        let (neighbors, propagated, source) = self.all_neighbors();
        let normals: Vec<_> = (0..self.face_neighbors.len())
            .map(|root| normal(self.corners(self.triangles[root])))
            .collect();
        let state = self.triangles[start].state;
        let mut visited = vec![false; self.triangles.len()];
        let mut queue = VecDeque::from([start]);
        let mut touching = Vec::new();
        while let Some(current) = queue.pop_front() {
            if visited[current] {
                continue;
            }
            visited[current] = true;
            selected[current] = true;
            touching.clear();
            let [v0, v1, v2] = self.triangles[current].vertices;
            let [n0, n1, n2] = neighbors[current];
            self.append_touching(n0, (v1, v0), &mut touching);
            self.append_touching(n1, (v2, v1), &mut touching);
            self.append_touching(n2, (v0, v2), &mut touching);
            touching.extend(
                propagated[current]
                    .into_iter()
                    .flatten()
                    .filter(|&index| self.triangles[index].splits() == 0),
            );
            let a = normals[source[current]];
            queue.extend(touching.iter().copied().filter(|&next| {
                let n = normals[source[next]];
                let dot = (n[0] * a[0] + n[1] * a[1] + n[2] * a[2]).clamp(0., 1.);
                !visited[next]
                    && self.triangles[next].state == state
                    && (angle < -EPSILON as f32 || f64::from(dot) >= limit)
            }));
        }
        selected
    }

    /// `remove_useless_children`: children that are leaves of one state collapse into their parent.
    pub(super) fn remove_useless_children(&mut self, index: usize) {
        let triangle = self.triangles[index];
        if triangle.splits() == 0 {
            return;
        }
        let children = &triangle.children[..=triangle.splits()];
        for &child in children {
            self.remove_useless_children(child);
        }
        let first = self.triangles[children[0]];
        if children.iter().any(|&child| {
            let child = self.triangles[child];
            child.splits() != 0 || child.state != first.state
        }) {
            return;
        }
        // `undivide_triangle` (:1198): the children are no longer reachable.
        self.triangles[index].code = 0;
        self.triangles[index].state = first.state;
    }

    /// One press: `bucket_fill_select_triangles` at `hit` on mesh triangle `root`, then
    /// `seed_fill_apply_on_triangles(state)`.
    pub(crate) fn paint(
        &mut self,
        (root, hit): (usize, [f32; 3]),
        (fill, state): (Option<f32>, u8),
    ) {
        let selected = self.bucket_fill_select((root, hit), fill);
        for (triangle, _) in self
            .triangles
            .iter_mut()
            .zip(selected)
            .filter(|(triangle, selected)| *selected && triangle.splits() == 0)
        {
            triangle.state = state;
        }
        for root in 0..self.face_neighbors.len() {
            self.remove_useless_children(root);
        }
    }

    /// `serialize`: each split or painted mesh triangle's nodes.
    pub(crate) fn serialize(&self) -> FacetsAnnotation {
        let mut annotation = FacetsAnnotation::default();
        for root in 0..self.face_neighbors.len() {
            let triangle = self.triangles[root];
            if triangle.splits() != 0 || triangle.state != 0 {
                annotation.mapping.push((root, annotation.codes.len()));
                self.serialize_tree(root, &mut annotation.codes);
            }
        }
        annotation
    }

    /// `serialize_recursive`: a node, then its children last to first.
    fn serialize_tree(&self, root: usize, codes: &mut Vec<u8>) {
        let mut stack = vec![root];
        while let Some(index) = stack.pop() {
            let triangle = self.triangles[index];
            if triangle.splits() == 0 {
                push_state(codes, triangle.state);
            } else {
                codes.push(triangle.code);
                stack.extend(&triangle.children[..=triangle.splits()]);
            }
        }
    }
}
