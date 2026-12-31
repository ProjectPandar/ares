//! `TriangleSelectorPatch::update_triangles_per_patch` / `update_selector_triangles` / `TrianglePatch::is_fragment`
//! (v2.5.5 `GLGizmoPainterBase.cpp:1382-1387,1492-1626`): gap-fill patch grouping and neighbour recolouring.

use super::Selector;
use std::collections::{BTreeSet, VecDeque};

type Neighbors = [Option<usize>; 3];

struct Patch {
    facet_indices: Vec<usize>,
    neighbor_types: BTreeSet<u8>,
    area: f64,
}

fn fragment_area(selector: &Selector, patch: &Patch) -> f64 {
    const GAP_AREA_MAX: f64 = 5.0;
    let mut total_area = 0.0_f64;
    for &facet in &patch.facet_indices {
        let [v0, v1, v2] = selector.triangles[facet]
            .vertices
            .map(|vertex| selector.vertices[vertex as usize]);
        let a = [v0[0] - v1[0], v0[1] - v1[1], v0[2] - v1[2]];
        let b = [v0[0] - v2[0], v0[1] - v2[1], v0[2] - v2[2]];
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let norm = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        total_area += f64::from(norm / 2.0);
        if total_area >= GAP_AREA_MAX {
            break;
        }
    }
    total_area
}

impl Selector {
    fn touching_triangles(
        &self,
        facet: usize,
        neighbors: [Option<usize>; 3],
        propagated: [Option<usize>; 3],
    ) -> Vec<usize> {
        let [v0, v1, v2] = self.triangles[facet].vertices;
        let mut touching = Vec::new();
        self.append_touching(neighbors[0], (v1, v0), &mut touching);
        self.append_touching(neighbors[1], (v2, v1), &mut touching);
        self.append_touching(neighbors[2], (v0, v2), &mut touching);
        touching.extend(
            propagated
                .into_iter()
                .flatten()
                .filter(|&neighbor| self.triangles[neighbor].splits() == 0),
        );
        touching
    }

    /// `TriangleSelectorPatch::update_triangles_per_patch` followed by `update_selector_triangles`: connected
    /// leaves of one state form patches; a patch with `area < gap_area` and a different-state neighbour takes the
    /// smallest neighbour state.
    fn collect_patch_neighbors(
        &self,
        current: usize,
        (neighbors, propagated): (Neighbors, Neighbors),
        start_state: u8,
        (patch, visited, queue): (&mut Patch, &[bool], &mut VecDeque<usize>),
    ) {
        let count = self.triangles.len();
        for neighbor in self.touching_triangles(current, neighbors, propagated) {
            if neighbor >= count || self.triangles[neighbor].splits() != 0 {
                continue;
            }
            let state = self.triangles[neighbor].state;
            if state != start_state {
                patch.neighbor_types.insert(state);
                continue;
            }
            if !visited[neighbor] {
                queue.push_back(neighbor);
            }
        }
    }

    fn collect_patch(
        &self,
        start: usize,
        visited: &mut [bool],
        (neighbors, propagated): (&[Neighbors], &[Neighbors]),
        start_state: u8,
    ) -> Patch {
        let mut patch = Patch {
            facet_indices: Vec::new(),
            neighbor_types: BTreeSet::new(),
            area: 0.0,
        };
        let mut queue = VecDeque::from([start]);
        while let Some(current) = queue.pop_front() {
            if visited[current] {
                continue;
            }
            patch.facet_indices.push(current);
            visited[current] = true;
            self.collect_patch_neighbors(
                current,
                (neighbors[current], propagated[current]),
                start_state,
                (&mut patch, visited, &mut queue),
            );
        }
        patch.area = fragment_area(self, &patch);
        patch
    }

    pub(crate) fn gap_fill(&mut self, gap_area: f32) {
        let (neighbors, propagated, _) = self.all_neighbors();
        let count = self.triangles.len();
        let mut reachable = vec![false; count];
        let mut stack: Vec<usize> = (0..self.face_neighbors.len()).collect();
        while let Some(index) = stack.pop() {
            if reachable[index] {
                continue;
            }
            reachable[index] = true;
            let triangle = self.triangles[index];
            if triangle.splits() != 0 {
                stack.extend(&triangle.children[..=triangle.splits()]);
            }
        }
        let mut visited = vec![false; count];
        let mut patches = Vec::new();
        let mut start_facet_idx = 0usize;
        loop {
            while start_facet_idx < count
                && (visited[start_facet_idx]
                    || !reachable[start_facet_idx]
                    || self.triangles[start_facet_idx].splits() != 0)
            {
                start_facet_idx += 1;
            }
            if start_facet_idx >= count {
                break;
            }
            let start_state = self.triangles[start_facet_idx].state;
            let patch = self.collect_patch(
                start_facet_idx,
                &mut visited,
                (&neighbors, &propagated),
                start_state,
            );
            patches.push(patch);
        }
        for patch in patches {
            if patch.area >= f64::from(gap_area) {
                continue;
            }
            let Some(&type_state) = patch.neighbor_types.iter().next() else {
                continue;
            };
            for facet in patch.facet_indices {
                self.triangles[facet].state = type_state;
            }
        }
    }
}
