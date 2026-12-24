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
