//! Qt null and mirror removal from Qhull 8.0.2 `poly2_r.c:3520–3543`,
//! `:3745–3824`, and `merge_r.c:471–484`.
//!
//! Copyright (c) 1993-2020 The Geometry Center.
//! See `QHULL-LICENSE.txt` for distribution and modification notices.

use super::{Facet, Hull, HullError, Id, TAIL};

#[derive(Default)]
struct TriangulationLinks {
    neighbors: Vec<[Id; 3]>,
    nulls: Vec<Id>,
    opposing: Vec<Id>,
    removed: Vec<bool>,
    mirrors: Vec<[Id; 2]>,
}

impl Hull {
    pub(super) fn qt_removed_facets(&mut self) -> Result<Vec<bool>, HullError> {
        let original_len = self.facets.len();
        let mut links = TriangulationLinks {
            neighbors: vec![[TAIL; 3]; original_len],
            opposing: vec![TAIL; self.ridges.len()],
            ..Default::default()
        };
        let mut parent = self.first();
        while parent != TAIL {
            if self.facets[parent].simplicial() {
                self.link_simplicial_neighbors(parent, &mut links);
            } else {
                self.link_qt_children(parent, &mut links)?;
            }
            parent = self.facets[parent].next;
        }
        self.facets.truncate(original_len);
        links.removed.resize(links.neighbors.len(), false);
        for null in std::mem::take(&mut links.nulls) {
            links.splice_null(null)?;
        }
        while let Some([a, b]) = links.mirrors.pop() {
            links.splice_mirror(a, b)?;
        }
        Ok(links.removed)
    }

    fn link_simplicial_neighbors(&self, parent: Id, links: &mut TriangulationLinks) {
        for (slot, &peer) in self.facets[parent].neighbors.iter().enumerate() {
            if self.facets[peer].simplicial() {
                links.neighbors[parent][slot] = peer;
            }
        }
    }

    fn link_qt_children(
        &mut self,
        parent: Id,
        links: &mut TriangulationLinks,
    ) -> Result<(), HullError> {
        let apex = self.facets[parent].vertices[0];
        let plane = self.facets[parent].plane;
        let start = self.facets.len();
        for slot in 0..self.facets[parent].ridges.len() {
            let ridge = self.facets[parent].ridges[slot];
            let edge = &self.ridges[ridge];
            let [a, b] = edge.vertices;
            let node = links.append(self, parent, ridge)?;
            let mut child = Facet::new(vec![apex, a, b], vec![TAIL; 3], edge.top == parent);
            child.plane = plane;
            child.set_has_plane(true);
            if node > start {
                self.facets[node - 1].next = node;
            }
            self.facets.push(child);
            if a == apex {
                links.nulls.push(node);
            }
        }
        let end = self.facets.len();
        if start < end {
            self.match_new_facets(start, true)?;
            for node in start..end {
                links.neighbors[node][1..].copy_from_slice(&self.facets[node].neighbors[1..]);
            }
        }
        Ok(())
    }
}

impl TriangulationLinks {
    fn append(&mut self, hull: &Hull, parent: Id, ridge: Id) -> Result<Id, HullError> {
        let node = self.neighbors.len();
        let other = hull.ridges[ridge].other(parent);
        let facet = &hull.facets[other];
        let peer = if facet.simplicial() {
            let slot = facet
                .neighbors
                .iter()
                .position(|&id| id == parent)
                .ok_or(HullError::Topology)?;
            self.neighbors[other][slot] = node;
            other
        } else {
            let peer = self.opposing[ridge];
            if peer == TAIL {
                self.opposing[ridge] = node;
            } else {
                self.neighbors[peer][0] = node;
            }
            peer
        };
        self.neighbors.push([peer, TAIL, TAIL]);
        Ok(node)
    }

    fn splice_null(&mut self, null: Id) -> Result<(), HullError> {
        let [a, b, _] = self.neighbors[null];
        self.relink([null, null], [a, b])?;
        self.removed[null] = true;
        Ok(())
    }

    fn splice_mirror(&mut self, a: Id, b: Id) -> Result<(), HullError> {
        let pairs = self.neighbors[a].into_iter().zip(self.neighbors[b]);
        for (left, right) in pairs {
            if (left == b && right == a)
                || (self.removed[left] && self.removed[right])
                || self.mirror_queued(left, right)
            {
                continue;
            }
            self.relink([a, b], [left, right])?;
        }
        self.removed[a] = true;
        self.removed[b] = true;
        Ok(())
    }

    fn relink(&mut self, [old_a, old_b]: [Id; 2], [a, b]: [Id; 2]) -> Result<(), HullError> {
        if a == TAIL || b == TAIL || a == b {
            return Err(HullError::Topology);
        }
        let a_has_b = self.neighbors[a].contains(&b);
        let b_has_a = self.neighbors[b].contains(&a);
        if a_has_b != b_has_a {
            return Err(HullError::Topology);
        }
        if a_has_b && !self.mirror_queued(a, b) {
            self.mirrors.push([a, b]);
        }
        let (ai, bi) = (self.slot(a, old_a)?, self.slot(b, old_b)?);
        self.neighbors[b][bi] = a;
        self.neighbors[a][ai] = b;
        Ok(())
    }

    fn mirror_queued(&self, a: Id, b: Id) -> bool {
        self.mirrors.contains(&[a, b]) || self.mirrors.contains(&[b, a])
    }

    fn slot(&self, node: Id, target: Id) -> Result<usize, HullError> {
        self.neighbors[node]
            .iter()
            .position(|&id| id == target)
            .ok_or(HullError::Topology)
    }
}
