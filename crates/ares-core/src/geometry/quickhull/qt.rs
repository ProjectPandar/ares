//! Ordered 3D hull state for Qhull 8.0.2's `Qt` path.
//!
//! Copyright (c) 1993-2020 The Geometry Center.
//! See `QHULL-LICENSE.txt` for distribution and modification notices.

use super::{
    ConvexHull3d, HullError,
    precision::{Plane, Point, Precision, dot},
};
mod cone;
mod matching;
mod merge;
mod output;
mod partition;
mod precision_check;
mod queue;
mod repair;
mod storage;
mod triangulation_links;

type Id = usize;
const TAIL: Id = 0;
use storage::{FacetBuffers, FacetFlags, Incidence, List, ShortList, recompute_furthest};
pub(super) fn triangulate(input: &[[f32; 3]]) -> Result<Option<ConvexHull3d>, HullError> {
    let points = input.iter().map(|p| p.map(f64::from)).collect();
    let Some(mut hull) = Hull::initial(points) else {
        return Ok(None);
    };
    hull.build()?;
    hull.check_precision()?;
    Ok(Some(hull.collect_mesh(input)?))
}

struct Facet {
    plane: Plane,
    furthest: f64,
    max_outside: f64,
    next: Id,
    prev: Id,
    cycle_next: Id,
    replacement: Id,
    visit: usize,
    centrum: Point,
    vertices: List,
    neighbors: List,
    ridges: Vec<Id>,
    outside: ShortList,
    coplanar: ShortList,
    flags: FacetFlags,
}

impl Facet {
    fn push_ridge(&mut self, ridge: Id) {
        self.set_ridge_set_exists(true);
        self.ridges.push(ridge);
    }

    fn new(vertices: impl Into<List>, neighbors: impl Into<List>, top: bool) -> Self {
        Self {
            plane: Plane {
                normal: [0.0; 3],
                offset: 0.0,
            },
            furthest: -f64::MAX,
            max_outside: 0.0,
            next: TAIL,
            prev: TAIL,
            cycle_next: TAIL,
            replacement: TAIL,
            visit: 0,
            centrum: [0.0; 3],
            vertices: vertices.into(),
            neighbors: neighbors.into(),
            ridges: Vec::new(),
            outside: ShortList::new(),
            coplanar: ShortList::new(),
            flags: FacetFlags::initial(top),
        }
    }

    fn distance(&self, point: Point) -> f64 {
        self.plane.distance(point)
    }
}

struct Ridge {
    vertices: [Id; 2],
    top: Id,
    bottom: Id,
    tested: bool,
    nonconvex: bool,
}

struct Hull {
    points: Vec<Point>,
    vertices: Vec<Id>,
    incidence: Vec<Incidence>,
    lost_ridge: Vec<bool>,
    deleted_vertices: Vec<Id>,
    structural_merges: std::collections::VecDeque<(Id, Option<Id>)>,
    facets: Vec<Facet>,
    ridges: Vec<Ridge>,
    free_ridges: Vec<Id>,
    facet_buffers: FacetBuffers,
    horizon_remaining: Vec<Id>,
    cursor: Id,
    new: Option<Id>,
    visible: Option<Id>,
    inside: Point,
    narrow: bool,
    find_best_new: bool,
    not_sharp: bool,
    precision: Precision,
    max_outside: f64,
    min_vertex: f64,
    wide_merge: bool,
    snapshot_outside: f64,
    merges: usize,
    visit: usize,
}

impl Hull {
    fn build(&mut self) -> Result<(), HullError> {
        while let Some((point, facet)) = self.next_furthest() {
            self.snapshot_outside = self.max_outside.max(self.precision.outer_limit());
            self.find_horizon(point, facet);
            self.make_cone(point).ok_or(HullError::Topology)?;
            let duplicates = self.match_new_facets(self.new.unwrap_or(TAIL), false)?;
            self.premerge(&duplicates).ok_or(if self.wide_merge {
                HullError::Precision
            } else {
                HullError::Topology
            })?;
            let search = if self.merges > 50
                || self
                    .suffix(self.new.unwrap_or(TAIL))
                    .any(|f| !self.facets[f].simplicial())
            {
                partition::Search::AllNew
            } else {
                partition::Search::Neighbor
            };
            self.partition_visible(search).ok_or(HullError::Topology)?;
            self.delete_visible();
            self.reset_new();
            self.find_best_new = false;
            self.not_sharp = false;
        }
        Ok(())
    }

    // qh_createsimplex and qh_initialhull. The set order is the reverse
    // of seed allocation; neighbor slot i omits vertex i.
    fn initial(points: Vec<Point>) -> Option<Self> {
        let (precision, seed) = Precision::initial(&points)?;
        let mut hull = Self {
            points,
            vertices: [TAIL].into_iter().chain(seed).collect(),
            incidence: vec![Incidence::default(); 5],
            lost_ridge: vec![false; 5],
            deleted_vertices: Vec::new(),
            structural_merges: Default::default(),
            facets: vec![Facet::new(List::new(), List::new(), false)],
            ridges: Vec::new(),
            free_ridges: Vec::new(),
            facet_buffers: FacetBuffers::default(),
            horizon_remaining: Vec::new(),
            cursor: TAIL,
            new: Some(TAIL),
            visible: None,
            inside: [0.0; 3],
            narrow: false,
            find_best_new: false,
            not_sharp: false,
            snapshot_outside: precision.outer_limit(),
            precision,
            max_outside: 0.0,
            min_vertex: 0.0,
            wide_merge: false,
            merges: 0,
            visit: 0,
        };
        for axis in 0..3 {
            for id in seed.into_iter().rev() {
                hull.inside[axis] += hull.points[id][axis];
            }
            hull.inside[axis] /= 4.0;
        }
        for skip in 0..4 {
            let vertices: List = (1..=4)
                .rev()
                .enumerate()
                .filter_map(|(i, v)| (i != skip).then_some(v))
                .collect();
            let neighbors: List = (1..=4).filter(|&f| f != skip + 1).collect();
            hull.push_facet(vertices, neighbors, skip % 2 == 0);
        }
        hull.set_plane(1);
        if hull.facets[1].distance(hull.inside) > hull.precision.round {
            for facet in &mut hull.facets[1..] {
                let top = facet.top();
                facet.set_top(!top);
            }
            hull.set_plane(1);
        }
        for id in 2..=4 {
            hull.set_plane(id);
        }
        if hull.facets[1..]
            .iter()
            .any(|f| f.distance(hull.inside) > hull.precision.round)
        {
            for facet in &mut hull.facets[1..] {
                let top = facet.top();
                facet.set_top(!top);
                facet.plane.orient_outside(hull.inside);
            }
        }
        for facet in &hull.facets[1..] {
            if facet.distance(hull.inside) >= -hull.precision.round {
                return None;
            }
            if facet
                .neighbors
                .iter()
                .any(|&n| 0.0 + dot(facet.plane.normal, hull.facets[n].plane.normal) < -0.99999999)
            {
                hull.narrow = true;
            }
        }
        hull.reset_new();
        hull.cursor = hull.first();
        hull.partition_initial(&seed);
        hull.reset_new();
        hull.cursor = hull.first();
        hull.initial_furthest();
        Some(hull)
    }

    fn vertex(&self, id: Id) -> Point {
        self.points[self.vertices[id]]
    }

    fn set_plane(&mut self, id: Id) {
        let facet = &self.facets[id];
        let vertices: [Id; 3] = facet.vertices.as_slice().try_into().unwrap();
        let plane = Plane::new(
            vertices.map(|v| self.vertex(v)),
            facet.top(),
            self.inside,
            &self.precision,
        );
        self.facets[id].plane = plane;
        self.facets[id].set_has_plane(true);
        self.facets[id].set_flipped(plane.distance(self.inside) >= -self.precision.round);
    }

    fn first(&self) -> Id {
        self.facets[TAIL].next
    }

    fn suffix(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors((id != TAIL).then_some(id), |&id| {
            let next = self.facets[id].next;
            (next != TAIL).then_some(next)
        })
    }

    fn push_facet(
        &mut self,
        vertices: impl Into<List>,
        neighbors: impl Into<List>,
        top: bool,
    ) -> Id {
        let id = self.facets.len();
        let vertices = vertices.into();
        let neighbors = self.facet_buffers.take_neighbors(neighbors);
        let mut facet = Facet::new(vertices, neighbors, top);
        facet.ridges = self.facet_buffers.take_ridges();
        facet.outside = self.facet_buffers.take_outside();
        facet.coplanar = self.facet_buffers.take_coplanar();
        for &vertex in &facet.vertices {
            self.incidence[vertex].insert(id);
        }
        facet.set_new(true);
        self.facets.push(facet);
        self.append(id);
        id
    }

    fn append(&mut self, id: Id) {
        if self.new == Some(TAIL) {
            self.new = Some(id);
            if self.visible == Some(TAIL) {
                self.visible = Some(id);
            }
        }
        if self.cursor == TAIL {
            self.cursor = id;
        }
        self.insert_before(id, TAIL);
    }

    fn insert_before(&mut self, id: Id, next: Id) {
        let prev = self.facets[next].prev;
        self.facets[id].prev = prev;
        self.facets[id].next = next;
        self.facets[prev].next = id;
        self.facets[next].prev = id;
    }

    fn unlink(&mut self, id: Id) {
        let prev = self.facets[id].prev;
        let next = self.facets[id].next;
        if self.new == Some(id) {
            self.new = Some(next);
        }
        if self.visible == Some(id) {
            self.visible = Some(next);
        }
        if self.cursor == id {
            self.cursor = next;
        }
        self.facets[prev].next = next;
        self.facets[next].prev = prev;
    }

    fn reset_new(&mut self) {
        let mut facet = self.new.take().unwrap_or(TAIL);
        while facet != TAIL {
            self.facets[facet].set_new(false);
            facet = self.facets[facet].next;
        }
    }

    fn initial_furthest(&mut self) {
        let mut best = TAIL;
        let mut distance = -f64::MAX;
        for id in self.suffix(self.first()) {
            let f = &self.facets[id];
            if !f.outside.is_empty() && f.furthest > distance {
                distance = f.furthest;
                best = id;
            }
        }
        if best != TAIL {
            self.unlink(best);
            self.insert_before(best, self.cursor);
            self.cursor = best;
        }
    }

    fn next_furthest(&mut self) -> Option<(Id, Id)> {
        while self.cursor != TAIL {
            let facet = &mut self.facets[self.cursor];
            if facet.outside.is_empty() {
                self.cursor = facet.next;
                continue;
            }
            if self.narrow && facet.not_furthest() {
                recompute_furthest(facet, &self.points);
            }
            if self.narrow && facet.furthest < self.precision.outside {
                self.cursor = facet.next;
                continue;
            }

            return facet.outside.pop().map(|point| (point, self.cursor));
        }
        None
    }
}
