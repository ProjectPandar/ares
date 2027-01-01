//! Label smoothing (`ColorUtils.cpp:187-365,820-980`): topological boundary
//! relaxation and geometric boundary smoothing with closest-point projection.

use std::collections::{HashMap, HashSet};

use super::aabb::AabbTree;

const TOPO_SMOOTH_WEIGHT_THRESHOLD: f64 = 0.3;
const EPSILON: f64 = 1e-6;

pub(super) fn smooth_region(
    vertices: &mut Vec<[f32; 3]>,
    faces: &[[u32; 3]],
    labels: &mut [usize],
    smooth_weight: f64,
) -> bool {
    if faces.len() != labels.len() {
        return false;
    }
    let mut points: Vec<[f64; 3]> = vertices
        .iter()
        .map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
        .collect();
    let neighbors = face_neighbors(faces);
    if smooth_weight >= TOPO_SMOOTH_WEIGHT_THRESHOLD {
        smooth_region_topo_boundary(&neighbors, labels);
    }
    if smooth_weight > EPSILON {
        smooth_region_geom_boundary(&mut points, faces, labels, &neighbors, smooth_weight);
    }
    *vertices = points
        .into_iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    true
}

/// Edge-adjacent faces in the CGAL `faces_around_face` order. For face
/// `[a, b, c]` Surface_mesh's face halfedge runs `c->a`, so the opposite faces
/// are ordered across `(c, a)`, `(a, b)`, `(b, c)`.
fn face_neighbors(faces: &[[u32; 3]]) -> Vec<[Option<usize>; 3]> {
    let mut edge_faces: HashMap<(u32, u32), [Option<usize>; 2]> = HashMap::new();
    for (index, face) in faces.iter().enumerate() {
        for edge in 0..3 {
            let a = face[edge];
            let b = face[(edge + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            let entry = edge_faces.entry(key).or_insert([None, None]);
            if entry[0].is_none() {
                entry[0] = Some(index);
            } else if entry[1].is_none() {
                entry[1] = Some(index);
            }
        }
    }
    let mut neighbors = vec![[None; 3]; faces.len()];
    for (index, face) in faces.iter().enumerate() {
        let edges = [(face[2], face[0]), (face[0], face[1]), (face[1], face[2])];
        for (slot, (a, b)) in edges.into_iter().enumerate() {
            let key = if a < b { (a, b) } else { (b, a) };
            neighbors[index][slot] = neighbor_slot(&edge_faces, &key, index);
        }
    }
    neighbors
}

fn neighbor_slot(
    edge_faces: &HashMap<(u32, u32), [Option<usize>; 2]>,
    key: &(u32, u32),
    index: usize,
) -> Option<usize> {
    let [first, second] = *edge_faces.get(key)?;
    if first == Some(index) { second } else { first }
}

fn smooth_region_topo_boundary(neighbors: &[[Option<usize>; 3]], labels: &mut [usize]) {
    for _ in 0..20 {
        let mut flipped = false;
        for (face, &adjacent) in neighbors.iter().enumerate() {
            if flip_face(adjacent, labels, face) {
                flipped = true;
            }
        }
        if !flipped {
            break;
        }
    }
}

fn flip_face(adjacent: [Option<usize>; 3], labels: &mut [usize], face: usize) -> bool {
    let label = labels[face];
    let mut same_label_count = 0usize;
    let mut counts = [(0usize, 0usize); 3];
    let mut count_len = 0usize;
    let mut max_adj_cnt = 0usize;
    let mut max_adj_label = label;
    for adj in adjacent.into_iter().flatten() {
        let adj_label = labels[adj];
        if adj_label == label {
            same_label_count += 1;
            continue;
        }
        let slot = counts[..count_len]
            .iter()
            .position(|&(candidate, _)| candidate == adj_label)
            .unwrap_or_else(|| {
                let slot = count_len;
                counts[count_len] = (adj_label, 0);
                count_len += 1;
                slot
            });
        counts[slot].1 += 1;
        if counts[slot].1 > max_adj_cnt {
            max_adj_cnt = counts[slot].1;
            max_adj_label = adj_label;
        }
    }
    if max_adj_cnt > same_label_count {
        labels[face] = max_adj_label;
        return true;
    }
    false
}

fn smooth_region_geom_boundary(
    points: &mut [[f64; 3]],
    faces: &[[u32; 3]],
    labels: &[usize],
    neighbors: &[[Option<usize>; 3]],
    smooth_weight: f64,
) {
    let mut feature_vertices: HashSet<usize> = HashSet::new();
    let mut boundary_edges: Vec<(usize, usize)> = Vec::new();
    let mut boundary_edge_set: HashSet<u64> = HashSet::new();
    let mut degrees: HashMap<usize, usize> = HashMap::new();
    let mut seen_edges: HashSet<(u32, u32)> = HashSet::new();
    for (face_index, face) in faces.iter().enumerate() {
        let face_neighbors = neighbors[face_index];
        for edge in 0..3 {
            let a = face[edge] as usize;
            let b = face[(edge + 1) % 3] as usize;
            let key = if face[edge] < face[(edge + 1) % 3] {
                (face[edge], face[(edge + 1) % 3])
            } else {
                (face[(edge + 1) % 3], face[edge])
            };
            if !seen_edges.insert(key) {
                continue;
            }
            let Some(adjacent) = face_neighbors[(edge + 1) % 3] else {
                continue;
            };
            let normal_1 = face_normal(points, face);
            let normal_2 = face_normal(points, &faces[adjacent]);
            if angle_between(normal_1, normal_2) > 45.0 {
                feature_vertices.insert(a);
                feature_vertices.insert(b);
            }
            if labels[face_index] == labels[adjacent] {
                continue;
            }
            boundary_edge_set.insert(edge_key(a, b));
            boundary_edges.push((a, b));
            *degrees.entry(a).or_insert(0) += 1;
            *degrees.entry(b).or_insert(0) += 1;
        }
    }
    if boundary_edges.is_empty() {
        return;
    }
    let mut vertex_edges: HashMap<usize, Vec<(usize, u64)>> = HashMap::new();
    for &(a, b) in &boundary_edges {
        let key = edge_key(a, b);
        vertex_edges.entry(a).or_default().push((b, key));
        vertex_edges.entry(b).or_default().push((a, key));
    }
    let mut visited: HashSet<u64> = HashSet::new();
    let mut polylines: Vec<Vec<usize>> = Vec::new();
    let mut open_nodes: Vec<usize> = degrees
        .iter()
        .filter(|&(_, &degree)| degree != 2)
        .map(|(&vertex, _)| vertex)
        .collect();
    open_nodes.sort_unstable();
    for src in open_nodes {
        let Some(edges) = vertex_edges.get(&src) else {
            continue;
        };
        for &(adj, key) in edges {
            if !boundary_edge_set.contains(&key) || visited.contains(&key) {
                continue;
            }
            visited.insert(key);
            if !degrees.contains_key(&adj) {
                continue;
            }
            let mut polyline = vec![src, adj];
            trace_polyline(&mut polyline, &mut visited, &vertex_edges, &degrees);
            polylines.push(polyline);
        }
    }
    for &(a, b) in &boundary_edges {
        let key = edge_key(a, b);
        if visited.contains(&key) {
            continue;
        }
        visited.insert(key);
        let mut polyline = vec![a, b];
        trace_polyline(&mut polyline, &mut visited, &vertex_edges, &degrees);
        polylines.push(polyline);
    }
    let tree = AabbTree::build(points, faces);
    let origin_weight = (1.0 - smooth_weight).max(0.0);
    {
        let mut smoother = PolylineSmoother {
            points,
            feature_vertices: &feature_vertices,
            smooth_weight,
            origin_weight,
            tree: tree.as_ref(),
        };
        for _ in 0..5 {
            for polyline in &polylines {
                smoother.smooth_polyline(polyline);
            }
        }
    }
    for polyline in &polylines {
        for &vertex in polyline {
            points[vertex] = tree.as_ref().map_or(points[vertex], |tree| {
                tree.closest_point(points[vertex], points)
            });
        }
    }
}

fn trace_polyline(
    polyline: &mut Vec<usize>,
    visited: &mut HashSet<u64>,
    vertex_edges: &HashMap<usize, Vec<(usize, u64)>>,
    degrees: &HashMap<usize, usize>,
) {
    while let Some(&current) = polyline.last() {
        if degrees.get(&current).copied() != Some(2) {
            return;
        }
        let Some(edges) = vertex_edges.get(&current) else {
            return;
        };
        if !extend_polyline(polyline, edges, visited, degrees) {
            return;
        }
    }
}

fn extend_polyline(
    polyline: &mut Vec<usize>,
    edges: &[(usize, u64)],
    visited: &mut HashSet<u64>,
    degrees: &HashMap<usize, usize>,
) -> bool {
    for &(neighbor, key) in edges {
        if visited.contains(&key) {
            continue;
        }
        visited.insert(key);
        if !degrees.contains_key(&neighbor) {
            continue;
        }
        polyline.push(neighbor);
        return true;
    }
    false
}

struct PolylineSmoother<'a> {
    points: &'a mut [[f64; 3]],
    feature_vertices: &'a HashSet<usize>,
    smooth_weight: f64,
    origin_weight: f64,
    tree: Option<&'a AabbTree>,
}

impl PolylineSmoother<'_> {
    fn smooth_polyline(&mut self, polyline: &[usize]) {
        let count = polyline.len();
        let mut smoothed = vec![[0.0; 3]; count];
        for index in 1..count - 1 {
            let target = self.target(polyline[index - 1], polyline[index + 1], polyline[index]);
            smoothed[index] = self
                .tree
                .map_or(target, |tree| tree.closest_point(target, self.points));
        }
        if polyline.first() == polyline.last()
            && count > 2
            && !self.feature_vertices.contains(&polyline[0])
        {
            let front = polyline[0];
            let target = self.target(polyline[1], polyline[count - 2], front);
            self.points[front] = self
                .tree
                .map_or(target, |tree| tree.closest_point(target, self.points));
        }
        for index in 1..count - 1 {
            if self.feature_vertices.contains(&polyline[index]) {
                continue;
            }
            self.points[polyline[index]] = smoothed[index];
        }
    }

    fn target(&self, first: usize, second: usize, center: usize) -> [f64; 3] {
        average_target(
            self.points[first],
            self.points[second],
            self.points[center],
            self.smooth_weight,
            self.origin_weight,
        )
    }
}

fn average_target(
    first: [f64; 3],
    second: [f64; 3],
    center: [f64; 3],
    smooth_weight: f64,
    origin_weight: f64,
) -> [f64; 3] {
    [0, 1, 2].map(|axis| {
        (first[axis] + second[axis]) * 0.5 * smooth_weight + center[axis] * origin_weight
    })
}

fn edge_key(a: usize, b: usize) -> u64 {
    if a < b {
        ((a as u64) << 32) | b as u64
    } else {
        ((b as u64) << 32) | a as u64
    }
}

fn face_normal(points: &[[f64; 3]], face: &[u32; 3]) -> [f64; 3] {
    let a = points[face[0] as usize];
    let b = points[face[1] as usize];
    let c = points[face[2] as usize];
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        n
    }
}

fn angle_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let normalize = |v: [f64; 3]| {
        let sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if sq > EPSILON {
            let len = sq.sqrt();
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            v
        }
    };
    let a = normalize(a);
    let b = normalize(b);
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if dot > 1.0 - EPSILON {
        0.0
    } else if dot < -1.0 + EPSILON {
        180.0
    } else {
        dot.acos() / std::f64::consts::PI * 180.0
    }
}
