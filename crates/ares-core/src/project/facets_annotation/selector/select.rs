//! TriangleSelector.cpp brush selection (v2.5.5 `3c88cf76`): select_patch / select_triangle,
//! seed_fill_select_triangles, and the overhang filter shared by brush and smart fill.

use super::{
    Selector, Vector,
    brush::SelectionCursor,
    brush_geometry::{normal_transform, world_normal_dot},
};
use crate::Transform3d;
use std::collections::VecDeque;

const EPSILON: f64 = 1e-4;

fn overhang_limit(highlight_by_angle_deg: f32) -> Option<f32> {
    (highlight_by_angle_deg > 0.0).then(|| {
        -crate::scalar_math::sincosf::cos(std::f32::consts::PI * highlight_by_angle_deg / 180.0)
    })
}

impl Selector {
    pub(super) fn set_edge_limit_cursor(&mut self, edge_limit: f32) {
        self.edge_limit_sqr = edge_limit * edge_limit;
    }

    fn undivide_triangle(&mut self, facet_idx: usize) {
        self.triangles[facet_idx].code = 0;
    }

    fn split_triangle_cursor(
        &mut self,
        facet_idx: usize,
        neighbors: [Option<usize>; 3],
        cursor: &dyn SelectionCursor,
    ) {
        if self.triangles[facet_idx].splits() != 0 {
            return;
        }
        let triangle = self.triangles[facet_idx];
        let [a, b, c] = triangle
            .vertices
            .map(|index| cursor.world_point(self.vertices[index as usize]));
        let sides = [
            super::dot(super::sub(c, b), super::sub(c, b)),
            super::dot(super::sub(a, c), super::sub(a, c)),
            super::dot(super::sub(b, a), super::sub(b, a)),
        ];
        let mut sides_to_split = Vec::new();
        let mut side_to_keep = 0;
        for (side, &length_squared) in sides.iter().enumerate() {
            if f64::from(length_squared) > f64::from(self.edge_limit_sqr) {
                sides_to_split.push(side);
            } else {
                side_to_keep = side;
            }
        }
        if sides_to_split.is_empty() {
            self.triangles[facet_idx].code = 0;
            return;
        }
        let special = if sides_to_split.len() == 2 {
            side_to_keep
        } else {
            sides_to_split[0]
        };
        self.triangles[facet_idx].code = (sides_to_split.len() as u8) | ((special as u8) << 2);
        self.perform_split(facet_idx, neighbors);
    }

    fn select_triangle_recursive_cursor(
        &mut self,
        (facet_idx, neighbors): (usize, [Option<usize>; 3]),
        cursor: &dyn SelectionCursor,
        (new_state, (triangle_splitting, select_partially)): (u8, (bool, bool)),
    ) -> bool {
        let triangle = self.triangles[facet_idx];
        let num_inside = cursor.vertices_inside(&self.vertices, triangle);
        if num_inside == 0
            && !cursor.is_pointer_in_triangle(&self.vertices, triangle)
            && !cursor.is_edge_inside_cursor(&self.vertices, triangle)
        {
            return false;
        }
        if num_inside == 3 {
            self.undivide_triangle(facet_idx);
            self.triangles[facet_idx].state = new_state;
            return true;
        }
        if triangle.splits() == 0 && triangle.state == new_state {
            return true;
        }
        if triangle_splitting {
            self.split_triangle_cursor(facet_idx, neighbors, cursor);
        }
        if (!triangle_splitting || select_partially) && self.triangles[facet_idx].splits() == 0 {
            self.triangles[facet_idx].state = new_state;
            return true;
        }
        let triangle = self.triangles[facet_idx];
        let splits = triangle.splits();
        if splits == 0 {
            // TriangleSelector.cpp:1009: a triangle that could not split further stays a leaf.
            return true;
        }
        for child in 0..=splits {
            let child_neighbors = self.child_neighbors(triangle, neighbors, child);
            self.select_triangle_recursive_cursor(
                (triangle.children[child], child_neighbors),
                cursor,
                (new_state, (triangle_splitting, select_partially)),
            );
        }
        true
    }

    fn select_triangle_cursor(
        &mut self,
        facet_idx: usize,
        cursor: &dyn SelectionCursor,
        new_state: u8,
        options: (bool, bool),
    ) -> bool {
        if !self.select_triangle_recursive_cursor(
            (facet_idx, self.face_neighbors[facet_idx]),
            cursor,
            (new_state, options),
        ) {
            return false;
        }
        self.remove_useless_children(facet_idx);
        true
    }

    fn triangle_passes_overhang(
        &self,
        triangle: usize,
        (normal_matrix, overhang_limit, up_direction): ([[f32; 3]; 3], Option<f32>, Vector),
    ) -> bool {
        let normal = self.face_normals[self.triangles[triangle].source_triangle];
        overhang_limit
            .is_none_or(|limit| world_normal_dot(normal_matrix, normal, up_direction) < limit)
    }

    fn select_patch_visit(
        &mut self,
        (facet, visited): (usize, &[bool]),
        cursor: &dyn SelectionCursor,
        (new_state, options): (u8, (bool, bool)),
        filter: ([[f32; 3]; 3], Option<f32>, Vector),
    ) -> bool {
        if visited[facet] || !self.triangle_passes_overhang(facet, filter) {
            return false;
        }
        self.select_triangle_cursor(facet, cursor, new_state, options)
    }

    /// Height Range press (`TriangleSelector.cpp:301-375,1167-1197`): selects every connected component
    /// with a facet touching the slab.
    pub(crate) fn paint_height_range(
        &mut self,
        facet_start: usize,
        (z_world, height): (f32, f32),
        trafo: Transform3d,
        state: u8,
    ) {
        let cursor = super::HeightRangeCursor::new(z_world, height, trafo);
        self.select_patch_cursor(
            facet_start,
            &cursor,
            state,
            (
                Some(trafo.without_translation()),
                true,
                false,
                0.0,
                [0.0, 0.0, 1.0],
            ),
        );
    }

    /// `select_patch` with the overhang filter (`TriangleSelector.cpp:301-375`).
    pub(crate) fn select_patch_cursor(
        &mut self,
        facet_start: usize,
        cursor: &dyn SelectionCursor,
        new_state: u8,
        (
            trafo_no_translate,
            triangle_splitting,
            select_partially,
            highlight_by_angle_deg,
            up_direction,
        ): (Option<Transform3d>, bool, bool, f32, Vector),
    ) {
        if self.old_cursor_radius_sqr != cursor.radius_sqr() {
            if cursor.is_height_range() {
                self.set_edge_limit_cursor(0.1);
                self.old_cursor_radius_sqr = 0.1;
            } else {
                self.set_edge_limit_cursor((cursor.radius_sqr().sqrt() / 5.0).min(0.05));
                self.old_cursor_radius_sqr = cursor.radius_sqr();
            }
        }
        let filter = (
            normal_transform(trafo_no_translate),
            overhang_limit(highlight_by_angle_deg),
            up_direction,
        );
        let options = (triangle_splitting, select_partially);
        let mut visited = vec![false; self.face_neighbors.len()];
        let start_facets = if cursor.is_height_range() {
            (0..self.face_neighbors.len())
                .filter(|&facet| {
                    cursor.is_edge_inside_cursor(&self.vertices, self.triangles[facet])
                })
                .collect::<Vec<_>>()
        } else {
            vec![facet_start]
        };
        for start in start_facets {
            if visited[start] {
                continue;
            }
            self.visit_patch_component((start, &mut visited), cursor, (new_state, options), filter);
        }
    }

    fn visit_patch_component(
        &mut self,
        (start, visited): (usize, &mut [bool]),
        cursor: &dyn SelectionCursor,
        state_options: (u8, (bool, bool)),
        filter: ([[f32; 3]; 3], Option<f32>, Vector),
    ) {
        let mut facets_to_check = vec![start];
        let mut facet_index = 0;
        while facet_index < facets_to_check.len() {
            let facet = facets_to_check[facet_index];
            if self.select_patch_visit((facet, visited), cursor, state_options, filter) {
                facets_to_check.extend(
                    self.face_neighbors[facet]
                        .into_iter()
                        .flatten()
                        .filter(|&neighbor| cursor.is_facet_visible(&self.face_normals, neighbor)),
                );
            }
            visited[facet] = true;
            facet_index += 1;
        }
    }

    fn queue_seed_neighbor(
        &self,
        (neighbor, current_normal): (usize, Vector),
        (visited, facet_angle_limit): (&[bool], f64),
        queue: &mut VecDeque<usize>,
    ) {
        if visited[neighbor] {
            return;
        }
        let neighbor_normal = self.face_normals[self.triangles[neighbor].source_triangle];
        let dot = f64::from(super::dot(neighbor_normal, current_normal).clamp(0.0, 1.0));
        if dot >= facet_angle_limit {
            queue.push_back(neighbor);
        }
    }

    fn queue_seed_neighbors(
        &self,
        current: usize,
        visited: &[bool],
        facet_angle_limit: f64,
        queue: &mut VecDeque<usize>,
    ) {
        let current_normal = self.face_normals[self.triangles[current].source_triangle];
        for neighbor in self.face_neighbors[current].into_iter().flatten() {
            self.queue_seed_neighbor(
                (neighbor, current_normal),
                (visited, facet_angle_limit),
                queue,
            );
        }
    }

    /// `seed_fill_select_triangles` (`TriangleSelector.cpp:386-440`) for Support/Fuzzy Smart Fill:
    /// state-independent connected faces within `seed_fill_angle`, with optional overhang filter.
    fn seed_fill_select(
        &self,
        root: usize,
        (seed_fill_angle, highlight_by_angle_deg, trafo_no_translate, up_direction): (
            f32,
            f32,
            Option<Transform3d>,
            Vector,
        ),
    ) -> Vec<bool> {
        let mut selected = vec![false; self.triangles.len()];
        let filter = (
            normal_transform(trafo_no_translate),
            overhang_limit(highlight_by_angle_deg),
            up_direction,
        );
        let facet_angle_limit = f64::from(crate::scalar_math::sincosf::cos(
            std::f32::consts::PI * seed_fill_angle / 180.0_f32,
        )) - EPSILON;
        let mut visited = vec![false; self.triangles.len()];
        let mut queue = VecDeque::from([root]);
        while let Some(current) = queue.pop_front() {
            if visited[current] {
                continue;
            }
            visited[current] = true;
            if !self.triangle_passes_overhang(current, filter) {
                continue;
            }
            let triangle = self.triangles[current];
            if triangle.splits() != 0 {
                queue.extend(
                    triangle.children[..=triangle.splits()]
                        .iter()
                        .copied()
                        .filter(|&child| !visited[child]),
                );
            } else {
                selected[current] = true;
            }
            if current < self.face_neighbors.len() {
                self.queue_seed_neighbors(current, &visited, facet_angle_limit, &mut queue);
            }
        }
        selected
    }

    /// Smart-fill press: select the angle-connected faces and apply `state`.
    pub(crate) fn paint_smart_fill(
        &mut self,
        root: usize,
        (seed_fill_angle, state, highlight_by_angle_deg, trafo_no_translate, up_direction): (
            f32,
            u8,
            f32,
            Option<Transform3d>,
            Vector,
        ),
    ) {
        let selected = self.seed_fill_select(
            root,
            (
                seed_fill_angle,
                highlight_by_angle_deg,
                trafo_no_translate,
                up_direction,
            ),
        );
        for (triangle, selected) in self.triangles.iter_mut().zip(selected) {
            if selected && triangle.splits() == 0 {
                triangle.state = state;
            }
        }
        for root in 0..self.face_neighbors.len() {
            self.remove_useless_children(root);
        }
    }

    /// Brush press with Circle/Sphere/Capsule cursor.
    pub(crate) fn paint_patch_cursor(
        &mut self,
        root: usize,
        cursor: &dyn SelectionCursor,
        (state, highlight_by_angle_deg, trafo_no_translate, up_direction): (
            u8,
            f32,
            Option<Transform3d>,
            Vector,
        ),
    ) {
        self.select_patch_cursor(
            root,
            cursor,
            state,
            (
                trafo_no_translate,
                true,
                false,
                highlight_by_angle_deg,
                up_direction,
            ),
        );
    }
}
