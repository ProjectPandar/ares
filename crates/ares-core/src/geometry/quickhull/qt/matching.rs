//! Cone spoke matching from Qhull 8.0.2 `poly_r.c:818–887` and
//! `poly2_r.c:2575–2754`.
//!
//! Copyright (c) 1993-2020 C.B. Barber.
//! See `QHULL-LICENSE.txt` for distribution and modification notices.

use std::collections::BTreeMap;

use smallvec::SmallVec;

use super::{Hull, HullError, Id, TAIL};

mod forced;

pub(super) const MERGE_RIDGE: Id = Id::MAX;
const DUPLICATE_RIDGE: Id = Id::MAX - 1;

type Spoke = (Id, usize);

// Keys are the vertex other than the shared apex. Within each hash chain,
// the first match stays in place and the second enters only upon a duplicate.
enum Spokes {
    Unmatched(Spoke),
    Matched(Spoke, Spoke),
    Duplicated(Vec<Spoke>),
}

#[derive(Default)]
struct PairChoice {
    close: Option<(Spoke, Spoke, f64)>,
    far: Option<(Spoke, Spoke, f64)>,
    same_vertices: bool,
}

impl Hull {
    pub(super) fn match_new_facets(
        &mut self,
        start: Id,
        tricoplanar: bool,
    ) -> Result<Vec<Id>, HullError> {
        let mut spokes = BTreeMap::new();
        let mut duplicates = SmallVec::<[Id; 16]>::new();
        let mut id = start;
        while id != TAIL {
            for slot in 1..3 {
                self.match_spoke(&mut spokes, &mut duplicates, (id, slot));
            }
            id = self.facets[id].next;
        }
        duplicates.sort_unstable();
        let duplicates: Vec<_> = duplicates.into_iter().collect();
        for &id in &duplicates {
            self.resolve_spokes(id, &spokes, tricoplanar)?;
        }
        let mut id = start;
        while id != TAIL {
            if self.facets[id].neighbors[1..].contains(&TAIL) {
                return Err(HullError::Topology);
            }
            if !self.facets[id].merge_horizon() && !self.facets[id].has_plane() {
                self.set_plane(id);
            }
            id = self.facets[id].next;
        }
        Ok(duplicates)
    }

    fn match_spoke(
        &mut self,
        spokes: &mut BTreeMap<Id, Spokes>,
        duplicates: &mut SmallVec<[Id; 16]>,
        spoke @ (id, slot): Spoke,
    ) {
        let edge = self.facets[id].vertices[3 - slot];
        let entry = spokes.entry(edge).or_insert(Spokes::Unmatched(spoke));
        let group = match entry {
            Spokes::Unmatched(first) if *first == spoke => return,
            Spokes::Unmatched(first) if self.opposite(*first, spoke) => {
                self.link_spokes(*first, spoke, false);
                *entry = Spokes::Matched(*first, spoke);
                return;
            }
            Spokes::Unmatched(first) => vec![*first, spoke],
            Spokes::Matched(first, second) => vec![*first, spoke, *second],
            Spokes::Duplicated(group) => {
                group.push(spoke);
                self.mark_spoke(spoke, duplicates);
                return;
            }
        };
        for &spoke in &group {
            self.mark_spoke(spoke, duplicates);
        }
        *entry = Spokes::Duplicated(group);
    }

    fn mark_spoke(&mut self, (id, slot): Spoke, duplicates: &mut SmallVec<[Id; 16]>) {
        self.facets[id].neighbors[slot] = DUPLICATE_RIDGE;
        if !duplicates.contains(&id) {
            duplicates.push(id);
        }
    }

    fn resolve_spokes(
        &mut self,
        id: Id,
        spokes: &BTreeMap<Id, Spokes>,
        tricoplanar: bool,
    ) -> Result<(), HullError> {
        for slot in 1..3 {
            if self.facets[id].neighbors[slot] != DUPLICATE_RIDGE {
                continue;
            }
            let edge = self.facets[id].vertices[3 - slot];
            let Spokes::Duplicated(group) = &spokes[&edge] else {
                return Err(HullError::Topology);
            };
            self.match_duplicates((id, slot), group, tricoplanar)?;
        }
        Ok(())
    }

    fn opposite(&self, (a, i): Spoke, (b, j): Spoke) -> bool {
        (i == j) != (self.facets[a].top() == self.facets[b].top())
    }

    fn link_spokes(&mut self, (a, i): Spoke, (b, j): Spoke, force: bool) {
        self.facets[a].neighbors[i] = if force { MERGE_RIDGE } else { b };
        self.facets[b].neighbors[j] = a;
    }

    fn match_duplicates(
        &mut self,
        start: Spoke,
        group: &[Spoke],
        tricoplanar: bool,
    ) -> Result<(), HullError> {
        let choice = self.choose_spokes(start, group)?;
        let (a, b, _) = choice
            .close
            .or(choice.far)
            .ok_or(HullError::DuplicateRidge)?;
        self.link_spokes(a, b, false);
        let mut deferred = choice.close.map(|(_, into, _)| into);
        let mut visited = SmallVec::<[Id; 8]>::new();
        let mut next = Some(start);
        while let Some(anchor) = next.take() {
            if !visited.contains(&anchor.0) {
                visited.push(anchor.0);
            }
            next = self.link_remaining(
                anchor,
                group,
                &visited,
                (!tricoplanar).then_some(&mut deferred),
            )?;
        }
        Ok(())
    }

    fn choose_spokes(&mut self, start: Spoke, group: &[Spoke]) -> Result<PairChoice, HullError> {
        let mut choice = PairChoice::default();
        let mut visited = SmallVec::<[Id; 8]>::new();
        let mut next = Some(start);
        while let Some(anchor) = next.take() {
            if !visited.contains(&anchor.0) {
                visited.push(anchor.0);
            }
            next = self.scan_spokes(anchor, group, &visited, &mut choice)?;
        }
        Ok(choice)
    }

    fn scan_spokes(
        &mut self,
        anchor @ (a, i): Spoke,
        group: &[Spoke],
        visited: &SmallVec<[Id; 8]>,
        choice: &mut PairChoice,
    ) -> Result<Option<Spoke>, HullError> {
        let mut next = None;
        for &candidate @ (b, j) in group.iter().filter(|&&(id, _)| !visited.contains(&id)) {
            if self.facets[b].neighbors[j] != DUPLICATE_RIDGE {
                return Err(HullError::Topology);
            }
            choice.same_vertices |= self.facets[a].vertices[i] == self.facets[b].vertices[j];
            if !self.opposite(anchor, candidate) {
                next = Some(candidate);
            } else if self.facets[a].neighbors[i] == DUPLICATE_RIDGE
                && self.consider_pair(anchor, candidate, choice)
            {
                break;
            }
        }
        Ok(next)
    }

    fn consider_pair(&mut self, a: Spoke, b: Spoke, choice: &mut PairChoice) -> bool {
        for id in [b.0, a.0] {
            if !self.facets[id].has_plane() {
                self.set_plane(id);
            }
        }
        let ab = self.facet_width(a.0, b.0);
        let ba = self.facet_width(b.0, a.0);
        if choice.same_vertices {
            choice.close = None;
            choice.far = Some((b, a, ab.min(ba)));
            return true;
        }
        let af = self.facets[a.0].flipped();
        let bf = self.facets[b.0].flipped();
        let limit = self.duplicate_ridge_limit();
        let preferred = if bf && !af && ba < limit {
            Some((b, a, ba, true))
        } else if af && !bf && ab < limit {
            Some((a, b, ab, true))
        } else if ba < limit && (!af || bf) {
            Some((b, a, ba, false))
        } else if ab < limit && (!bf || af) {
            Some((a, b, ab, false))
        } else {
            None
        };
        if let Some((from, into, width, prefer_flipped)) = preferred {
            if choice.close.is_none_or(|(prior, _, distance)| {
                let flipped = self.facets[prior.0].flipped();
                (prefer_flipped && !flipped) || ((!flipped || prefer_flipped) && width < distance)
            }) {
                choice.close = Some((from, into, width));
            }
        } else if choice.close.is_none() {
            let width = if !af || bf { ab.min(ba) } else { ba };
            if choice.far.is_none_or(|(_, _, distance)| width > distance) {
                choice.far = Some((b, a, width));
            }
        }
        false
    }

    fn link_remaining(
        &mut self,
        anchor @ (a, i): Spoke,
        group: &[Spoke],
        visited: &SmallVec<[Id; 8]>,
        mut deferred: Option<&mut Option<Spoke>>,
    ) -> Result<Option<Spoke>, HullError> {
        let mut next = None;
        for &candidate @ (b, j) in group.iter().filter(|&&(id, _)| !visited.contains(&id)) {
            if self.facets[b].neighbors[j] != DUPLICATE_RIDGE {
                continue;
            }
            if !self.opposite(anchor, candidate) {
                next = Some(candidate);
                continue;
            }
            if self.facets[a].neighbors[i] != DUPLICATE_RIDGE {
                continue;
            }
            let replace = deferred.as_mut().and_then(|pair| pair.take());
            self.link_spokes(anchor, candidate, deferred.is_some() && replace.is_none());
            if let Some((facet, slot)) = replace {
                self.facets[facet].neighbors[slot] = MERGE_RIDGE;
            }
        }
        if self.facets[a].neighbors[i] == DUPLICATE_RIDGE {
            return Err(HullError::Topology);
        }
        Ok(next)
    }
}
