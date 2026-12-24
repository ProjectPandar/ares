#![allow(clippy::excessive_nesting, clippy::too_many_arguments)]
//! Weighted hole-patch search over a Delaunay or extended edge space,
//! with order-dependence detection (`Triangulate_hole_polyline.h:763-1176`).
use std::collections::{BTreeSet, HashMap};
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

fn pair(i: usize, j: usize) -> Key {
    if i < j {
        (i as u32, j as u32)
    } else {
        (j as u32, i as u32)
    }
}

fn triangle_valid(
    points: &[Point],
    existing: &[(usize, usize)],
    i: usize,
    m: usize,
    k: usize,
) -> bool {
    if predicates::collinear(points[i], points[m], points[k]) {
        return false;
    }
    if i + 1 != m && existing.binary_search(&(i, m)).is_ok() {
        return false;
    }
    if m + 1 != k && existing.binary_search(&(m, k)).is_ok() {
        return false;
    }
    !existing.binary_search(&(k, i)).is_ok()
}

fn triangle_weight(
    points: &[Point],
    q: Option<&[Point]>,
    i: usize,
    j: usize,
    k: usize,
    left_apex: i32,
    right_apex: i32,
) -> Weight {
    let n = points.len();
    let verts = [i, j, k];
    let mut ang_max = 0.0f64;
    for e in 0..3 {
        let v0 = verts[e];
        let v1 = verts[(e + 1) % 3];
        let other = verts[(e + 2) % 3];
        let border = v0 + 1 == v1 || (v0 == n - 1 && v1 == 0);
        let mut angle = 0.0;
        if border {
            if let Some(q) = q {
                angle = cubic::bend(points[v0], points[v1], points[other], q[v0]);
            }
        } else {
            if e == 2 {
                continue;
            }
            let apex = if e == 0 { left_apex } else { right_apex };
            if apex != -1 {
                angle = cubic::bend(points[v0], points[v1], points[other], points[apex as usize]);
            }
        }
        ang_max = ang_max.max(angle);
    }
    let dq = [
        points[j][0] - points[i][0],
        points[j][1] - points[i][1],
        points[j][2] - points[i][2],
    ];
    let dr = [
        points[k][0] - points[i][0],
        points[k][1] - points[i][1],
        points[k][2] - points[i][2],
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

struct Solver<'a> {
    points: &'a [Point],
    q: Option<&'a [Point]>,
    existing: &'a [(usize, usize)],
    cands: &'a HashMap<Key, Vec<u32>>,
    cap: usize,
    memo: HashMap<Key, Option<Rc<Vec<Outcome>>>>,
    nodes: Vec<Node>,
    intern: HashMap<(u32, u32, u32, u32, u32), u32>,
}

fn same_outcome(a: &Outcome, b: &Outcome) -> bool {
    a.weight == b.weight && a.apex == b.apex && a.node == b.node
}

impl<'a> Solver<'a> {
    fn node(&mut self, v0: u32, v2: u32, v1: u32, left: u32, right: u32) -> u32 {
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

    fn solve(&mut self, v0: u32, v1: u32) -> Option<Rc<Vec<Outcome>>> {
        let key = (v0, v1);
        if let Some(entry) = self.memo.get(&key) {
            return entry.clone();
        }
        if v0 + 1 == v1 {
            let out = Rc::new(vec![Outcome {
                weight: Weight::DEFAULT,
                apex: -1,
                node: 0,
            }]);
            self.memo.insert(key, Some(out.clone()));
            return Some(out);
        }
        let candidates = self.cands.get(&key).cloned().unwrap_or_default();
        struct CandSet {
            outcomes: Vec<Outcome>,
            max_w: Weight,
        }
        let mut cand_sets: Vec<CandSet> = Vec::new();
        for v2 in candidates {
            if v2 < v0 || v2 > v1 || v2 == v0 || v2 == v1 {
                continue;
            }
            let (i, m, k) = (v0 as usize, v2 as usize, v1 as usize);
            if !triangle_valid(self.points, self.existing, i, m, k) {
                continue;
            }
            let lo = match self.solve(v0, v2) {
                Some(x) => x,
                None => {
                    self.memo.insert(key, None);
                    return None;
                }
            };
            let ro = match self.solve(v2, v1) {
                Some(x) => x,
                None => {
                    self.memo.insert(key, None);
                    return None;
                }
            };
            if lo.is_empty() || ro.is_empty() {
                continue;
            }
            let mut outcomes = Vec::new();
            for l in lo.iter() {
                for r in ro.iter() {
                    let tri = triangle_weight(self.points, self.q, i, m, k, l.apex, r.apex);
                    let mut w = Weight::DEFAULT;
                    w = w.add(l.weight);
                    w = w.add(r.weight);
                    w = w.add(tri);
                    let node = self.node(v0, v2, v1, l.node, r.node);
                    let o = Outcome {
                        weight: w,
                        apex: v2 as i32,
                        node,
                    };
                    if outcomes.iter().any(|x| same_outcome(x, &o)) {
                        continue;
                    }
                    outcomes.push(o);
                    if outcomes.len() > self.cap {
                        self.memo.insert(key, None);
                        return None;
                    }
                }
            }
            if outcomes.is_empty() {
                continue;
            }
            let mut max_w = outcomes[0].weight;
            for o in &outcomes {
                if max_w.lt(o.weight) {
                    max_w = o.weight;
                }
            }
            cand_sets.push(CandSet { outcomes, max_w });
        }
        let mut out: Vec<Outcome> = Vec::new();
        for (i, chosen) in cand_sets.iter().enumerate() {
            let mut bound = Weight::NOT_VALID;
            let mut first = true;
            for (j, other) in cand_sets.iter().enumerate() {
                if i == j {
                    continue;
                }
                if first || other.max_w.lt(bound) {
                    bound = other.max_w;
                    first = false;
                }
            }
            for o in &chosen.outcomes {
                if !first && bound.lt(o.weight) {
                    continue;
                }
                if out.iter().any(|x| same_outcome(x, o)) {
                    continue;
                }
                out.push(o.clone());
                if out.len() > self.cap {
                    self.memo.insert(key, None);
                    return None;
                }
            }
        }
        let out = Some(Rc::new(out));
        self.memo.insert(key, out.clone());
        out
    }

    fn lambda(&self, node: u32, map: &mut HashMap<Key, u32>) {
        if node == 0 {
            return;
        }
        let n = &self.nodes[(node - 1) as usize];
        map.insert((n.v0, n.v1), n.v2);
        self.lambda(n.left, map);
        self.lambda(n.right, map);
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
        points,
        q,
        existing,
        cands,
        cap: 16,
        memo: HashMap::new(),
        nodes: Vec::new(),
        intern: HashMap::new(),
    };
    let root = (0u32, (n - 1) as u32);
    let Some(outcomes) = solver.solve(root.0, root.1) else {
        return SearchResult::OrderDependent;
    };
    match outcomes.len() {
        0 => SearchResult::NoPatch,
        1 => {
            if !outcomes[0].weight.valid() || outcomes[0].node == 0 {
                return SearchResult::NoPatch;
            }
            let mut lambda = HashMap::new();
            solver.lambda(outcomes[0].node, &mut lambda);
            SearchResult::Patch(lambda)
        }
        _ => SearchResult::OrderDependent,
    }
}

pub(super) fn edge_map(faces: &[[u32; 3]], n: usize) -> HashMap<Key, Vec<u32>> {
    let mut map: HashMap<Key, BTreeSet<u32>> = HashMap::new();
    for &[a, b, c] in faces {
        for (x, y, z) in [(a, b, c), (b, c, a), (c, a, b)] {
            if x < n as u32 && y < n as u32 && z < n as u32 {
                map.entry(pair(x as usize, y as usize))
                    .or_default()
                    .insert(z);
            }
        }
    }
    map.into_iter()
        .map(|(k, v)| (k, v.into_iter().collect()))
        .collect()
}

pub(super) fn extra_graph(
    base: &HashMap<Key, Vec<u32>>,
    edge_exist: &[bool],
    n: usize,
) -> HashMap<Key, Vec<u32>> {
    let mut graph: HashMap<Key, BTreeSet<u32>> = HashMap::new();
    for (&(a, b), vs) in base {
        graph.entry((a, b)).or_default().extend(vs.iter().copied());
    }
    for (i, &exists) in edge_exist.iter().enumerate().take(n) {
        if exists {
            continue;
        }
        let (v0, v1) = if i == n - 1 {
            (0usize, n - 1)
        } else {
            (i, i + 1)
        };
        let key = pair(v0, v1);
        for j in 0..n {
            if j == v0 || j == v1 {
                continue;
            }
            graph.entry(key).or_default().insert(j as u32);
            graph.entry(pair(j, v0)).or_default().insert(v1 as u32);
            graph.entry(pair(j, v1)).or_default().insert(v0 as u32);
        }
    }
    graph
        .into_iter()
        .map(|(k, v)| (k, v.into_iter().collect()))
        .collect()
}

pub(super) fn trace(ring: &[usize], lambda: &HashMap<Key, u32>) -> Option<Vec<[usize; 3]>> {
    super::super::cdt2::trace(ring, |i, k| {
        lambda.get(&(i as u32, k as u32)).map(|&v| v as usize)
    })
}
