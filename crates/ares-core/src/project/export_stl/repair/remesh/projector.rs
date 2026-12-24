//! Closest-point projector over the original mesh triangles
//! (`Mesh_projection_functor`, `repair_self_intersections.h:1067-1095`).
use super::super::aabb_tree::{AabbTree, Visitor, point_bounds};
use super::geom::{self, Point};
use super::mesh::Mesh;
use super::project::closest_point_on_triangle;

pub(super) struct Projector {
    triangles: Vec<[Point; 3]>,
    tree: AabbTree,
}

impl Projector {
    pub(super) fn new(mesh: &Mesh) -> Self {
        let triangles: Vec<[Point; 3]> = mesh
            .live_faces()
            .into_iter()
            .map(|f| {
                let h = mesh.halfedge(f);
                [
                    mesh.points[mesh.target(h)],
                    mesh.points[mesh.target(mesh.next(h))],
                    mesh.points[mesh.source(h)],
                ]
            })
            .collect();
        let boxes = triangles
            .iter()
            .map(|triangle| point_bounds(triangle))
            .collect();
        let tree = AabbTree::new(boxes, |index, axis| triangles[index][0][axis]);
        Self { triangles, tree }
    }

    pub(super) fn closest_point(&self, query: Point) -> Point {
        let mut best = Best {
            triangles: &self.triangles,
            query,
            point: query,
            dist: f64::INFINITY,
        };
        self.tree.traverse(query, &mut best);
        best.point
    }
}

struct Best<'a> {
    triangles: &'a [[Point; 3]],
    query: Point,
    point: Point,
    dist: f64,
}

impl Visitor for Best<'_> {
    fn leaf(&mut self, index: usize) {
        let tri = self.triangles[index];
        let p = closest_point_on_triangle(self.query, tri[0], tri[1], tri[2]);
        let d = geom::squared_distance(self.query, p);
        if d < self.dist || (d == self.dist && p != self.point) {
            self.dist = d;
            self.point = p;
        }
    }

    fn enter(&mut self, distance: f64, _farthest: f64) -> bool {
        distance <= self.dist * (1.0 + 1e-12) + 1e-300
    }

    fn after_left(&mut self, distance: f64) -> bool {
        distance <= self.dist * (1.0 + 1e-12) + 1e-300
    }

    fn child_checks(&self, _range: usize) -> (bool, bool) {
        (true, true)
    }
}
