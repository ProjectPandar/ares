//! CGAL stitch_borders.h:332-377,564-683,684-792,893-1116,1329-1388.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use super::{Point, Surface, find, key, ordered};

/// The first border edge stays, the second one is removed.
type Pair = (usize, usize);

struct Stitcher<'a> {
    points: &'a [Point],
    surface: &'a mut Surface,
    incident: Vec<Vec<usize>>,
}

pub(super) fn run(points: &[Point], surface: &mut Surface) {
    let mut incident = vec![Vec::new(); points.len()];
    for (index, face) in surface.faces.iter().enumerate() {
        for &v in face {
            incident[v].push(index);
        }
    }
    let mut stitcher = Stitcher {
        points,
        surface,
        incident,
    };
    stitcher.within_cycles();
    let all: Vec<_> = stitcher.surface.borders.keys().copied().collect();
    stitcher.collect_and_stitch(&all);
    stitcher.within_cycles();
}

impl Stitcher<'_> {
    fn within_cycles(&mut self) {
        for mut cycle in self.surface.cycles() {
            let (rest, stitched) = self.zip(cycle[0]);
            let Some(start) = rest else {
                continue;
            };
            if stitched {
                cycle = self.surface.cycle(start);
            }
            self.collect_and_stitch(&cycle);
        }
    }

    fn ends(&self, edge: usize) -> [Point; 2] {
        let (from, to) = self.surface.ends(edge);
        [self.points[from], self.points[to]]
    }

    /// Zip one range after another, each from a vertex between two matching
    /// edges. Returns a border edge that is left, if any,
    /// and whether a pair was stitched (:893-1050).
    fn zip(&mut self, mut start: usize) -> (Option<usize>, bool) {
        let mut stitched = false;
        let mut unstitchable = HashSet::new();
        while let Some(left) = self.zip_start(start, &unstitchable) {
            let (pairs, rest) = self.zip_range(left, &mut unstitchable);
            if self.stitch(pairs.clone()) {
                stitched = true;
            } else {
                unstitchable.extend(pairs.into_iter().flat_map(|(a, b)| [a, b]));
            }
            let Some(rest) = rest else {
                return (None, stitched);
            };
            start = rest;
        }
        (Some(start), stitched)
    }

    /// The first edge after `start` that matches the one behind it.
    fn zip_start(&self, start: usize, unstitchable: &HashSet<usize>) -> Option<usize> {
        let mut left = self.surface.borders[&start].next;
        while left != start {
            let right = self.surface.borders[&left].next;
            let [from, to] = self.ends(left);
            if from == self.ends(right)[1] && from != to && !unstitchable.contains(&left) {
                return Some(left);
            }
            left = right;
        }
        None
    }

    /// The matching pairs outwards from `left`, and an edge behind them.
    fn zip_range(
        &self,
        mut left: usize,
        unstitchable: &mut HashSet<usize>,
    ) -> (Vec<Pair>, Option<usize>) {
        let borders = &self.surface.borders;
        let mut right = borders[&left].next;
        let mut pairs = Vec::new();
        loop {
            let (l, r) = (borders[&left], borders[&right]);
            if l.face == r.face {
                unstitchable.insert(left);
                return (pairs, Some(right));
            }
            pairs.push((left, right));
            if l.prev == right || l.prev == r.next {
                return (pairs, None);
            }
            (left, right) = (l.prev, r.next);
            let [from, to] = self.ends(right);
            if self.ends(left)[0] != to || from == to {
                return (pairs, Some(right));
            }
        }
    }

    /// Pair in second-occurrence order. A third use invalidates the pair
    /// even if two of the three directions are complementary (:344-377).
    fn collect_and_stitch(&mut self, edges: &[usize]) {
        let mut seen = HashMap::new();
        let mut pairs: Vec<Option<Pair>> = Vec::new();
        for &edge in edges {
            let ends = self.ends(edge);
            let (first, slot) = match seen.entry(ordered(key(ends[0]), key(ends[1]))) {
                Entry::Vacant(entry) => {
                    entry.insert((edge, None));
                    continue;
                }
                Entry::Occupied(entry) => entry.into_mut(),
            };
            if let Some(index) = *slot {
                pairs[index] = None;
                continue;
            }
            *slot = Some(pairs.len());
            let face = |e| self.surface.borders[e].face;
            let compatible = self.ends(*first) == [ends[1], ends[0]] && face(first) != face(&edge);
            pairs.push(compatible.then_some((*first, edge)));
        }
        self.stitch(pairs.into_iter().flatten().collect());
    }

    /// Returns whether a pair was stitched.
    fn stitch(&mut self, mut pairs: Vec<Pair>) -> bool {
        let mut merged = self.merged(&pairs);
        let blocked = self.conflicts(&mut merged);
        if !blocked.is_empty() {
            pairs.retain(|&(a, b)| {
                let ((p, q), (r, s)) = (self.surface.ends(a), self.surface.ends(b));
                [p, q, r, s].iter().all(|v| !blocked.contains(v))
            });
            merged = self.merged(&pairs);
        }
        for &(a, b) in &pairs {
            let ((a_from, a_to), (b_from, b_to)) = (self.surface.ends(a), self.surface.ends(b));
            for v in [a_to, b_from, b_to, a_from] {
                merged.replace(v, self.surface, &mut self.incident);
            }
        }
        for &(kept, removed) in &pairs {
            self.surface.link(
                self.surface.borders[&removed].prev,
                self.surface.borders[&kept].next,
            );
            self.surface.link(
                self.surface.borders[&kept].prev,
                self.surface.borders[&removed].next,
            );
        }
        // The kept halfedge becomes the representative of the removed
        // edge's face (:655-671). The face stores its target first.
        for &(kept, removed) in &pairs {
            let (face, corner) = self.surface.corner(removed);
            self.surface.edges[face][corner] = kept;
            self.surface.faces[face].rotate_left((corner + 1) % 3);
            self.surface.edges[face].rotate_left((corner + 1) % 3);
        }
        for &(kept, removed) in &pairs {
            self.surface.borders.remove(&kept);
            self.surface.borders.remove(&removed);
            self.surface.free_edges.push(removed);
        }
        !pairs.is_empty()
    }

    fn merged(&self, pairs: &[Pair]) -> Merged {
        let mut merged = Merged::default();
        for &(a, b) in pairs {
            let ((a_from, a_to), (b_from, b_to)) = (self.surface.ends(a), self.surface.ends(b));
            merged.join(a_to, b_from);
            merged.join(a_from, b_to);
        }
        merged
    }

    /// A merged edge can stand for one old edge or for two border edges.
    /// Block the vertices of every other collision (:713-762).
    fn conflicts(&self, merged: &mut Merged) -> HashSet<usize> {
        let mut groups = HashMap::<_, HashMap<usize, (usize, usize)>>::new();
        for v in merged.vertices.clone() {
            let sides = self.incident[v].iter().flat_map(|&index| {
                let [a, b, c] = self.surface.faces[index];
                let edges = self.surface.edges[index].into_iter();
                edges.zip([(a, b), (b, c), (c, a)])
            });
            for (edge, ends) in sides.filter(|&(_, (from, to))| from == v || to == v) {
                let after = ordered(merged.find(ends.0), merged.find(ends.1));
                let group = groups.entry(after).or_default();
                group.insert(edge, ends);
            }
        }
        let border = |edge: &usize| self.surface.borders.contains_key(edge);
        groups
            .into_values()
            .filter(|group| group.len() > 2 || (group.len() == 2 && !group.keys().all(border)))
            .flat_map(|group| group.into_values().flat_map(|(a, b)| [a, b]))
            .collect()
    }
}

#[derive(Default)]
struct Merged {
    vertices: Vec<usize>,
    slots: HashMap<usize, usize>,
    parents: Vec<usize>,
    sizes: Vec<usize>,
}

impl Merged {
    fn slot(&mut self, v: usize) -> usize {
        *self.slots.entry(v).or_insert_with(|| {
            self.vertices.push(v);
            self.sizes.push(1);
            self.parents.push(self.parents.len());
            self.parents.len() - 1
        })
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.slot(a), self.slot(b));
        let (a, b) = (find(&mut self.parents, a), find(&mut self.parents, b));
        if a != b {
            // The larger set keeps its vertex, the second one on a tie.
            let (kept, joined) = if self.sizes[a] > self.sizes[b] {
                (a, b)
            } else {
                (b, a)
            };
            self.parents[joined] = kept;
            self.sizes[kept] += self.sizes[joined];
        }
    }

    fn find(&mut self, v: usize) -> usize {
        match self.slots.get(&v) {
            Some(&slot) => self.vertices[find(&mut self.parents, slot)],
            None => v,
        }
    }

    /// Move the faces of a merged vertex to the kept one and free its slot.
    fn replace(&mut self, v: usize, surface: &mut Surface, incident: &mut [Vec<usize>]) {
        let kept = self.find(v);
        if kept == v {
            return;
        }
        let moved = std::mem::take(&mut incident[v]);
        for &face in &moved {
            let corners = surface.faces[face].iter_mut();
            corners
                .filter(|corner| **corner == v)
                .for_each(|corner| *corner = kept);
        }
        incident[kept].extend(moved);
        surface.free_vertices.push(v);
    }
}
