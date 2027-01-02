//! TriangleSelector.cpp::remap_painting (:2498-2617), TriangleCursor selection
//! (:301-375, :970-1033, :1035-1094) and overlap tests (:3020-3037).

pub(crate) use super::super::tree::closest_facet;
use super::super::tree::{build_tree, traverse, triangle_bounds_for};
use super::{
    Selector, Triangle, Vector,
    cursor::{TOLERANCE, TriangleCursor, check_normal, segments_intersect_proj},
    paint::inside,
};
use crate::{SliceError, project::facets_annotation::FacetsAnnotation};

fn check_overlap(paint: [Vector; 3], target: [Vector; 3]) -> bool {
    let [pa, pb, pc] = paint;
    let [ta, tb, tc] = target;
    if inside(ta, paint) || inside(tb, paint) || inside(tc, paint) {
        return true;
    }
    if inside(pa, target) || inside(pb, target) || inside(pc, target) {
        return true;
    }
    let n1 = super::cross(super::sub(pb, pa), super::sub(pc, pa));
    let n2 = super::cross(super::sub(tb, ta), super::sub(tc, ta));
    let n_abs = [
        n1[0].abs() + n2[0].abs(),
        n1[1].abs() + n2[1].abs(),
        n1[2].abs() + n2[2].abs(),
    ];
    let axis = if n_abs[0] >= n_abs[1] && n_abs[0] >= n_abs[2] {
        0
    } else if n_abs[1] >= n_abs[2] {
        1
    } else {
        2
    };
    let (u_axis, v_axis) = ((axis + 1) % 3, (axis + 2) % 3);
    let edges = [
        (pa, pb, ta, tb),
        (pa, pb, tb, tc),
        (pa, pb, tc, ta),
        (pb, pc, ta, tb),
        (pb, pc, tb, tc),
        (pb, pc, tc, ta),
        (pc, pa, ta, tb),
        (pc, pa, tb, tc),
        (pc, pa, tc, ta),
    ];
    edges
        .into_iter()
        .any(|(p1, p2, q1, q2)| segments_intersect_proj(p1, p2, q1, q2, (u_axis, v_axis)))
}

impl Selector {
    fn set_edge_limit(&mut self, edge_limit: f32) {
        self.edge_limit_sqr = edge_limit.powf(2.0);
    }

    fn select_patch(&mut self, facet_start: usize, cursor: &TriangleCursor, new_state: u8) {
        if self.old_cursor_radius_sqr != cursor.radius_sqr {
            self.set_edge_limit((cursor.radius_sqr.sqrt() / 5.0).min(0.05));
            self.old_cursor_radius_sqr = cursor.radius_sqr;
        }
        let mut visited = vec![false; self.face_neighbors.len()];
        let mut facets_to_check = vec![facet_start];
        let mut facet_index = 0;
        while facet_index < facets_to_check.len() {
            let facet = facets_to_check[facet_index];
            if !visited[facet] && self.select_triangle(facet, cursor, new_state) {
                let visible = self.face_neighbors[facet]
                    .into_iter()
                    .flatten()
                    .filter(|&neighbor| cursor.is_facet_visible(&self.face_normals, neighbor));
                facets_to_check.extend(visible);
            }
            visited[facet] = true;
            facet_index += 1;
        }
    }

    fn select_triangle(
        &mut self,
        facet_idx: usize,
        cursor: &TriangleCursor,
        new_state: u8,
    ) -> bool {
        if !self.select_triangle_recursive(
            facet_idx,
            self.face_neighbors[facet_idx],
            cursor,
            new_state,
        ) {
            return false;
        }
        self.remove_useless_children(facet_idx);
        true
    }

    fn select_triangle_recursive(
        &mut self,
        facet_idx: usize,
        neighbors: [Option<usize>; 3],
        cursor: &TriangleCursor,
        new_state: u8,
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
            self.triangles[facet_idx].code = 0;
            self.triangles[facet_idx].state = new_state;
            return true;
        }
        if triangle.splits() == 0 && triangle.state == new_state {
            return true;
        }
        // remap_painting selects with triangle_splitting=true, select_partially=true.
        self.split_triangle(facet_idx, neighbors);
        if self.triangles[facet_idx].splits() == 0 {
            self.triangles[facet_idx].state = new_state;
            return true;
        }
        let triangle = self.triangles[facet_idx];
        for child in 0..=triangle.splits() {
            let child_neighbors = self.child_neighbors(triangle, neighbors, child);
            self.select_triangle_recursive(
                triangle.children[child],
                child_neighbors,
                cursor,
                new_state,
            );
        }
        true
    }

    fn split_triangle(&mut self, facet_idx: usize, neighbors: [Option<usize>; 3]) {
        if self.triangles[facet_idx].splits() != 0 {
            return;
        }
        let triangle = self.triangles[facet_idx];
        let [a, b, c] = triangle.vertices.map(|index| self.vertices[index as usize]);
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
}

pub(crate) fn remap_painting(
    source_painting: &FacetsAnnotation,
    source_vertices: &[[f32; 3]],
    source_triangles: &[[u32; 3]],
    target: (&[[f32; 3]], &[[u32; 3]], Option<&FacetsAnnotation>),
) -> Result<FacetsAnnotation, SliceError> {
    let (target_vertices, target_triangles, existing) = target;
    remap_painting_onto(
        (source_painting, source_vertices, source_triangles),
        (target_vertices, target_triangles),
        existing,
    )
}

pub(crate) fn remap_painting_onto(
    (source_painting, source_vertices, source_triangles): (
        &FacetsAnnotation,
        &[[f32; 3]],
        &[[u32; 3]],
    ),
    (target_vertices, target_triangles): (&[[f32; 3]], &[[u32; 3]]),
    existing: Option<&FacetsAnnotation>,
) -> Result<FacetsAnnotation, SliceError> {
    if source_painting.codes.is_empty() {
        return Ok(FacetsAnnotation::default());
    }
    let mut source_selector = Selector::from_geometry(source_vertices.to_vec(), source_triangles)?;
    source_selector.decode(source_painting);
    let painted: Vec<Triangle> = source_selector
        .triangles
        .iter()
        .copied()
        .filter(|triangle| triangle.splits() == 0 && triangle.state != 0)
        .collect();
    if painted.is_empty() {
        return Ok(FacetsAnnotation::default());
    }
    let mut target_selector = Selector::from_geometry(target_vertices.to_vec(), target_triangles)?;
    if let Some(existing) = existing
        && !existing.codes.is_empty()
    {
        target_selector.decode(existing);
    }

    let target_tree = build_tree(target_vertices, target_triangles);
    for triangle in painted {
        let [pv0, pv1, pv2] = triangle
            .vertices
            .map(|index| source_selector.vertices[index as usize]);
        let mut bounds = triangle_bounds_for(pv0, pv1, pv2);
        let [minimum, maximum] = &mut bounds;
        for (minimum, maximum) in minimum.iter_mut().zip(maximum.iter_mut()) {
            *minimum -= TOLERANCE;
            *maximum += TOLERANCE;
        }
        let norm_a = source_selector.face_normals[triangle.source_triangle];
        traverse(&target_tree, &bounds, |face_idx| {
            let norm_b = target_selector.face_normals[face_idx];
            let [ta, tb, tc] =
                target_triangles[face_idx].map(|index| target_vertices[index as usize]);
            if check_normal(norm_b, [-norm_a[0], -norm_a[1], -norm_a[2]])
                && check_overlap([pv0, pv1, pv2], [ta, tb, tc])
            {
                let cursor = TriangleCursor::build(&source_selector, triangle);
                target_selector.select_patch(face_idx, &cursor, triangle.state);
            }
        });
    }
    Ok(target_selector.serialize())
}
