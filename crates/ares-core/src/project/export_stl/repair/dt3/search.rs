//! Weighted hole-patch search over a Delaunay or extended edge space,
//! with order-dependence detection (`Triangulate_hole_polyline.h:763-1176`).
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::super::cubic;
use super::predicates;

type Point = [f64; 3];
type Key = (u32, u32);

#[derive(Clone, Copy, PartialEq)]
struct Weight {
    angle: f64,
    area: f64,
}

impl Weight {
    const DEFAULT: Self = Self {
        angle: 0.0,
        area: 0.0,
    };
    const NOT_VALID: Self = Self {
        angle: -1.0,
        area: -1.0,
    };
    fn valid(self) -> bool {
        self != Self::NOT_VALID
    }
    fn add(self, other: Self) -> Self {
        Self {
            angle: self.angle.max(other.angle),
            area: self.area + other.area,
        }
    }
    fn lt(self, other: Self) -> bool {
        if self.angle == other.angle {
            self.area < other.area
        } else {
            self.angle < other.angle
        }
    }
}

struct Geometry<'a> {
    points: &'a [Point],
    q: Option<&'a [Point]>,
    existing: &'a [(usize, usize)],
}

impl Geometry<'_> {
    fn valid(&self, [i, m, k]: [usize; 3]) -> bool {
        if predicates::collinear(self.points[i], self.points[m], self.points[k]) {
            return false;
        }
        if i + 1 != m && self.existing.binary_search(&(i, m)).is_ok() {
            return false;
        }
        if m + 1 != k && self.existing.binary_search(&(m, k)).is_ok() {
            return false;
        }
        !self.existing.binary_search(&(k, i)).is_ok()
    }

    fn edge_angle(&self, v0: usize, v1: usize, other: usize, apex: i32) -> f64 {
        let n = self.points.len();
        if v0 + 1 == v1 || (v0 == n - 1 && v1 == 0) {
            return self.q.map_or(0.0, |q| {
                cubic::bend(self.points[v0], self.points[v1], self.points[other], q[v0])
            });
        }
        if apex == -1 {
            return 0.0;
        }
        cubic::bend(
            self.points[v0],
            self.points[v1],
            self.points[other],
            self.points[apex as usize],
        )
    }

    fn weight(&self, [i, j, k]: [usize; 3], [left_apex, right_apex]: [i32; 2]) -> Weight {
        let verts = [i, j, k];
        let mut ang_max = 0.0f64;
        for e in 0..3 {
            let v0 = verts[e];
            let v1 = verts[(e + 1) % 3];
            let other = verts[(e + 2) % 3];
            if e == 2 && !(v0 + 1 == v1 || (v0 == self.points.len() - 1 && v1 == 0)) {
                continue;
            }
            let apex = if e == 0 { left_apex } else { right_apex };
            ang_max = ang_max.max(self.edge_angle(v0, v1, other, apex));
        }
        let dq = [
            self.points[j][0] - self.points[i][0],
            self.points[j][1] - self.points[i][1],
            self.points[j][2] - self.points[i][2],
        ];
        let dr = [
            self.points[k][0] - self.points[i][0],
            self.points[k][1] - self.points[i][1],
            self.points[k][2] - self.points[i][2],
        ];
        let vx = dq[1] * dr[2] - dq[2] * dr[1];
        let vy = dq[2] * dr[0] - dq[0] * dr[2];
        let vz = dq[0] * dr[1] - dq[1] * dr[0];
        let area = ((vx * vx + vy * vy + vz * vz) / 4.0).sqrt();
        Weight {
            angle: ang_max,
            area,
        }
    }
}

#[derive(Clone)]
struct Outcome {
    weight: Weight,
    apex: i32,
    node: u32,
}

struct Node {
    v0: u32,
    v2: u32,
    v1: u32,
    left: u32,
    right: u32,
}

struct CandSet {
    outcomes: Vec<Outcome>,
    max_w: Weight,
}

struct Solver<'a> {
    geo: Geometry<'a>,
    cands: &'a HashMap<Key, Vec<u32>>,
    cap: usize,
    memo: HashMap<Key, Option<Rc<Vec<Outcome>>>>,
    nodes: Vec<Node>,
    intern: HashMap<(u32, u32, u32, u32, u32), u32>,
    base: Rc<Vec<Outcome>>,
}

fn same_outcome(a: &Outcome, b: &Outcome) -> bool {
    a.weight == b.weight && a.apex == b.apex && a.node == b.node
}

fn push_outcome(outcomes: &mut Vec<Outcome>, o: Outcome, cap: usize) -> Option<()> {
    if outcomes.iter().all(|x| !same_outcome(x, &o)) {
        outcomes.push(o);
    }
    (outcomes.len() <= cap).then_some(())
}

impl Solver<'_> {
    fn node(&mut self, (v0, v2, v1): (u32, u32, u32), [left, right]: [u32; 2]) -> u32 {
        let key = (v0, v2, v1, left, right);
        if let Some(&id) = self.intern.get(&key) {
            return id;
        }
        let id = self.nodes.len() as u32 + 1;
        self.nodes.push(Node {
            v0,
            v2,
            v1,
            left,
            right,
        });
        self.intern.insert(key, id);
        id
    }

    fn valid_candidates(&self, v0: u32, v1: u32) -> Vec<u32> {
        let key = (v0, v1);
        self.cands
            .get(&key)
            .into_iter()
            .flatten()
            .copied()
            .filter(|&v2| {
                v2 > v0 && v2 < v1 && self.geo.valid([v0 as usize, v2 as usize, v1 as usize])
            })
            .collect()
    }

    fn reachable_keys(&self, root: Key) -> Vec<Key> {
        let mut seen = HashSet::new();
        let mut keys = Vec::new();
        let mut stack = vec![root];
        while let Some((v0, v1)) = stack.pop() {
            if v0 + 1 == v1 || !seen.insert((v0, v1)) {
                continue;
            }
            keys.push((v0, v1));
            for v2 in self.valid_candidates(v0, v1) {
                stack.push((v0, v2));
                stack.push((v2, v1));
            }
        }
        keys.sort_by_key(|&(v0, v1)| v1 - v0);
        keys
    }

    fn outcomes(&self, key: Key) -> Option<Rc<Vec<Outcome>>> {
        if key.0 + 1 == key.1 {
            return Some(self.base.clone());
        }
        self.memo.get(&key).cloned().flatten()
    }

    fn combine(
        &mut self,
        (v0, v2, v1): (u32, u32, u32),
        lo: &[Outcome],
        ro: &[Outcome],
    ) -> Option<Vec<Outcome>> {
        let tri = [v0 as usize, v2 as usize, v1 as usize];
        let mut outcomes = Vec::new();
        for l in lo {
            for r in ro {
                let tri_w = self.geo.weight(tri, [l.apex, r.apex]);
                let w = Weight::DEFAULT.add(l.weight).add(r.weight).add(tri_w);
                let node = self.node((v0, v2, v1), [l.node, r.node]);
                let o = Outcome {
                    weight: w,
                    apex: v2 as i32,
                    node,
                };
                push_outcome(&mut outcomes, o, self.cap)?;
            }
        }
        Some(outcomes)
    }

    fn candidate_set(&mut self, (v0, v1): Key, v2: u32) -> Option<Option<CandSet>> {
        let lo = self.outcomes((v0, v2))?;
        let ro = self.outcomes((v2, v1))?;
        if lo.is_empty() || ro.is_empty() {
            return Some(None);
        }
        let outcomes = self.combine((v0, v2, v1), &lo, &ro)?;
        if outcomes.is_empty() {
            return Some(None);
        }
        let mut max_w = outcomes[0].weight;
        for o in &outcomes {
            if max_w.lt(o.weight) {
                max_w = o.weight;
            }
        }
        Some(Some(CandSet { outcomes, max_w }))
    }

    fn compute(&mut self, key: Key) -> Option<Rc<Vec<Outcome>>> {
        let mut sets = Vec::new();
        for v2 in self.valid_candidates(key.0, key.1) {
            match self.candidate_set(key, v2)? {
                Some(set) => sets.push(set),
                None => continue,
            }
        }
        let mut out = Vec::new();
        for (i, chosen) in sets.iter().enumerate() {
            let bound = sets
                .iter()
                .enumerate()
                .filter(|&(j, _)| i != j)
                .map(|(_, other)| other.max_w)
                .reduce(|a, b| if b.lt(a) { b } else { a });
            for o in chosen
                .outcomes
                .iter()
                .filter(|o| bound.is_none_or(|b| !b.lt(o.weight)))
            {
                push_outcome(&mut out, o.clone(), self.cap)?;
            }
        }
        Some(Rc::new(out))
    }

    fn lambda(&self, node: u32) -> HashMap<Key, u32> {
        let mut map = HashMap::new();
        let mut stack = vec![node];
        while let Some(id) = stack.pop() {
            if id == 0 {
                continue;
            }
            let n = &self.nodes[(id - 1) as usize];
            map.insert((n.v0, n.v1), n.v2);
            stack.push(n.left);
            stack.push(n.right);
        }
        map
    }
}

pub(super) enum SearchResult {
    Patch(HashMap<Key, u32>),
    NoPatch,
    OrderDependent,
}

pub(super) fn search(
    points: &[Point],
    q: Option<&[Point]>,
    existing: &[(usize, usize)],
    cands: &HashMap<Key, Vec<u32>>,
    n: usize,
) -> SearchResult {
    let mut solver = Solver {
        geo: Geometry {
            points,
            q,
            existing,
        },
        cands,
        cap: 16,
        memo: HashMap::new(),
        nodes: Vec::new(),
        intern: HashMap::new(),
        base: Rc::new(vec![Outcome {
            weight: Weight::DEFAULT,
            apex: -1,
            node: 0,
        }]),
    };
    let root = (0u32, (n - 1) as u32);
    let keys = solver.reachable_keys(root);
    for key in keys {
        let result = solver.compute(key);
        solver.memo.insert(key, result);
    }
    let Some(outcomes) = solver.outcomes(root) else {
        return SearchResult::OrderDependent;
    };
    if outcomes.len() != 1 {
        return if outcomes.is_empty() {
            SearchResult::NoPatch
        } else {
            SearchResult::OrderDependent
        };
    }
    if !outcomes[0].weight.valid() || outcomes[0].node == 0 {
        return SearchResult::NoPatch;
    }
    SearchResult::Patch(solver.lambda(outcomes[0].node))
}
