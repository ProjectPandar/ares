//! Search-space edge maps (`Edge_graph`, missing border edges) and patch trace.
use std::collections::{BTreeSet, HashMap};

type Key = (u32, u32);

fn pair(i: usize, j: usize) -> Key {
    if i < j {
        (i as u32, j as u32)
    } else {
        (j as u32, i as u32)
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

pub(super) struct CandidateSpace {
    base: HashMap<Key, Vec<u32>>,
    incident: Vec<[u32; 2]>,
    missing_border: Vec<bool>,
    n: usize,
}

impl CandidateSpace {
    pub(super) fn new(
        base: HashMap<Key, Vec<u32>>,
        missing: impl Iterator<Item = (usize, usize)>,
        n: usize,
    ) -> Self {
        let mut incident = vec![[u32::MAX; 2]; n];
        let mut missing_border = vec![false; n];
        for (v0, v1) in missing {
            let a = v0.min(v1);
            let b = v0.max(v1);
            let border = if b == a + 1 { a } else { n - 1 };
            missing_border[border] = true;
            add_incident(&mut incident[a], b as u32);
            add_incident(&mut incident[b], a as u32);
        }
        Self {
            base,
            incident,
            missing_border,
            n,
        }
    }

    pub(super) fn candidates(&self, (a, b): Key) -> Vec<u32> {
        let mut out = match self.base.get(&(a, b)) {
            Some(v) => v.clone(),
            None => Vec::new(),
        };
        let is_missing = (b == a + 1 && self.missing_border[a as usize])
            || (a == 0 && b as usize == self.n - 1 && self.missing_border[self.n - 1]);
        if is_missing {
            out.extend((0..self.n as u32).filter(|&j| j != a && j != b));
        }
        for &x in self.incident[a as usize]
            .iter()
            .chain(self.incident[b as usize].iter())
        {
            if x != u32::MAX && x != b && x != a {
                out.push(x);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

fn add_incident(slot: &mut [u32; 2], x: u32) {
    if slot[0] == u32::MAX {
        slot[0] = x;
    } else {
        slot[1] = x;
    }
}

pub(super) fn trace(ring: &[usize], lambda: &HashMap<Key, u32>) -> Option<Vec<[usize; 3]>> {
    super::super::cdt2::trace(ring, |i, k| {
        lambda.get(&(i as u32, k as u32)).map(|&v| v as usize)
    })
}

/// `Tracer_polyline_incomplete`: emit each parent before its right subtree
/// and then its left subtree, with no closing-edge rotation.
pub(super) fn trace_polyline(n: usize, lambda: &HashMap<Key, u32>) -> Option<Vec<[usize; 3]>> {
    let mut stack = vec![(0usize, n - 1)];
    let mut out = Vec::new();
    while let Some((first, second)) = stack.pop() {
        if first + 1 == second {
            continue;
        }
        let la = *lambda.get(&(first as u32, second as u32))? as usize;
        out.push([first, la, second]);
        stack.push((first, la));
        stack.push((la, second));
    }
    Some(out)
}
