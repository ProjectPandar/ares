//! Duplicate-ridge preparation and merging from Qhull 8.0.2
//! `merge_r.c:2192–2261` and `:1542–1635`.
//!
//! Copyright (c) 1993-2020 C.B. Barber.
//! See `QHULL-LICENSE.txt` for distribution and modification notices.

use std::collections::BTreeSet;

use super::{DUPLICATE_RIDGE, Hull, Id, MERGE_RIDGE, TAIL};

impl Hull {
    pub(in super::super) fn mark_duplicate_ridges(
        &mut self,
        facets: &[Id],
    ) -> Option<Vec<[Id; 2]>> {
        let mut forced = Vec::new();
        let mut missing = BTreeSet::new();
        for &a in facets {
            self.find_forced_pairs(a, facets, &mut forced, &mut missing)?;
        }
        if forced.is_empty() {
            return missing.is_empty().then_some(forced);
        }
        let extra = forced.iter().map(|&[a, _]| a).collect();
        for &id in missing.difference(&extra) {
            self.make_ridges(id);
        }
        for &[a, b] in &forced {
            if extra.contains(&b) && self.facets[b].neighbors.contains(&a) {
                return None;
            }
            self.facets[b].neighbors.push(a);
            self.make_ridges(a);
        }
        for &id in facets {
            // qh_makeridges skips the unmatched half while it creates explicit
            // ridges. Non-simplicial facets can now discard that placeholder.
            self.facets[id].neighbors.retain(|id| *id != MERGE_RIDGE);
        }
        Some(forced)
    }

    fn find_forced_pairs(
        &self,
        a: Id,
        facets: &[Id],
        forced: &mut Vec<[Id; 2]>,
        missing: &mut BTreeSet<Id>,
    ) -> Option<()> {
        for &b in &self.facets[a].neighbors {
            if b == MERGE_RIDGE {
                missing.insert(a);
                continue;
            }
            if b == DUPLICATE_RIDGE {
                return None;
            }
            if facets.binary_search(&b).is_err() {
                continue;
            }
            let reciprocal = self.facets[b].neighbors.contains(&a);
            if reciprocal && self.facets[b].vertices != self.facets[a].vertices {
                continue;
            }
            forced.push([a, b]);
            if reciprocal {
                break;
            }
        }
        Some(())
    }

    pub(in super::super) fn merge_duplicate_ridges(
        &mut self,
        pairs: Vec<[Id; 2]>,
        new: &[Id],
    ) -> Option<()> {
        if pairs.is_empty() {
            return Some(());
        }
        for [a, b] in pairs {
            self.merge_duplicate_pair(a, b)?;
        }
        for &id in new {
            if self.facets[id].neighbors.len() < 3 {
                self.add_structural_merge(id, None);
            }
        }
        self.merge_structural()?;
        Some(())
    }

    fn merge_duplicate_pair(&mut self, a: Id, b: Id) -> Option<()> {
        let (a, b) = (self.replacement(a)?, self.replacement(b)?);
        if a == b {
            return Some(());
        }
        if a == TAIL || b == TAIL || !self.facets[b].neighbors.contains(&a) {
            return None;
        }
        let ab = self.facet_width(a, b);
        let ba = self.facet_width(b, a);
        let limit = self.duplicate_ridge_limit();
        let af = self.facets[a].flipped();
        let bf = self.facets[b].flipped();
        let from_a = if ab < ba {
            !(bf && !af && ba < limit)
        } else {
            af && !bf && ab < limit
        };
        let (from, into) = if from_a { (a, b) } else { (b, a) };
        self.merge_width(from, into)?;
        self.merge_facets(from, into, false)?;
        self.merge_structural()?;
        Some(())
    }

    pub(super) fn duplicate_ridge_limit(&self) -> f64 {
        50.0 * (self.one_merge() + self.precision.round)
    }

    pub(super) fn facet_width(&self, a: Id, b: Id) -> f64 {
        let target = &self.facets[b];
        self.facets[a]
            .vertices
            .iter()
            .filter(|&&v| target.vertices.binary_search_by(|p| v.cmp(p)).is_err())
            .map(|&v| target.distance(self.vertex(v)).abs())
            .fold(0.0, f64::max)
    }
}
