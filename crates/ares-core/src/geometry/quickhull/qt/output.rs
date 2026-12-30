//! Qhull 8.0.2 `poly2_r.c::qh_triangulate` and Orca's ordered mesh collection.
//!
//! Copyright (c) 1993-2020 The Geometry Center.
//! See `QHULL-LICENSE.txt` for distribution and modification notices.

use std::collections::BTreeSet;

use super::{Hull, HullError, Id, Point};
use crate::geometry::ConvexHull3d;

struct Triangle {
    facet: Id,
    vertices: [Id; 3],
    plane_normal: Point,
}

impl Hull {
    pub(super) fn collect_mesh(&mut self, input: &[[f32; 3]]) -> Result<ConvexHull3d, HullError> {
        let triangles = self.output_triangles()?;
        let mut unique = BTreeSet::new();
        let repeated = triangles.iter().any(|triangle| {
            let mut key = triangle.vertices;
            key.sort_unstable();
            !unique.insert(key)
        });
        let removed = if repeated {
            self.qt_removed_facets()?
        } else {
            Vec::new()
        };
        let mut mesh = ConvexHull3d {
            vertices: Vec::new(),
            facets: Vec::new(),
            normals: Vec::new(),
        };
        let mut map = vec![u32::MAX; self.vertices.len()];
        for triangle in triangles {
            if !removed.get(triangle.facet).copied().unwrap_or(false) {
                self.collect_triangle(
                    triangle.vertices,
                    triangle.plane_normal,
                    (&mut mesh, &mut map),
                    input,
                );
            }
        }
        Ok(mesh)
    }

    fn output_triangles(&self) -> Result<Vec<Triangle>, HullError> {
        let mut triangles = Vec::new();
        let mut child_id = self.facets.len();
        // Qt moves the polygons to the end, appending children in ridge order.
        // Null children consume IDs and are removed before vertex packing.
        for id in self
            .suffix(self.first())
            .filter(|&id| self.facets[id].simplicial())
        {
            let facet = &self.facets[id];
            triangles.push(Triangle {
                facet: id,
                vertices: facet
                    .vertices
                    .as_slice()
                    .try_into()
                    .map_err(|_| HullError::Topology)?,
                plane_normal: facet.plane.normal,
            });
        }
        for id in self
            .suffix(self.first())
            .filter(|&id| !self.facets[id].simplicial())
        {
            let facet = &self.facets[id];
            let apex = facet.vertices[0];
            let children = facet
                .ridges
                .iter()
                .enumerate()
                .filter_map(|(offset, &ridge)| {
                    let [a, b] = self.ridges[ridge].vertices;
                    (a != apex).then_some(Triangle {
                        facet: child_id + offset,
                        vertices: [apex, a, b],
                        plane_normal: facet.plane.normal,
                    })
                });
            triangles.extend(children);
            child_id += facet.ridges.len();
        }
        Ok(triangles)
    }

    // TriangleMesh.cpp::its_convex_hull. Allocate the vertex indices before
    // fixing their winding, as the order of first encounter is observable.
    fn collect_triangle(
        &self,
        vertices: [Id; 3],
        plane_normal: Point,
        (mesh, map): (&mut ConvexHull3d, &mut [u32]),
        input: &[[f32; 3]],
    ) {
        let mut indices = vertices.map(|id| {
            if map[id] == u32::MAX {
                map[id] = mesh.vertices.len() as u32;
                mesh.vertices.push(input[self.vertices[id]]);
            }
            map[id]
        });
        let [a, b, c] = indices.map(|index| mesh.vertices[index as usize]);
        let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
        let v: [f32; 3] = std::array::from_fn(|i| c[i] - b[i]);
        let [x, y, z] = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let [nx, ny, nz] = plane_normal;
        if f64::from(x) * nx + f64::from(y) * ny + f64::from(z) * nz < 0.0 {
            indices.swap(1, 2);
        }
        mesh.facets.push(indices);
        mesh.normals.push(plane_normal.map(|c| c as f32));
    }
}
