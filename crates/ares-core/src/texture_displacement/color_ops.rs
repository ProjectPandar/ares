//! `TextureDisplacement.cpp:2571-2712`: colour despeckle and small-region merging.

use crate::measure::topology::{NO_NEIGHBOR, build_face_neighbors};
use crate::texture_bake::IndexedTriangleSet;

type Vec3f = [f32; 3];

fn sub(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Vec3f, b: Vec3f) -> Vec3f {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(v: Vec3f) -> f32 {
    (v[0] * v[0] + (v[1] * v[1] + v[2] * v[2])).sqrt()
}

fn neighbor(neighbors: &[[u32; 3]], face: usize, edge: usize, count: usize) -> Option<usize> {
    let index = neighbors[face][edge];
    (index != NO_NEIGHBOR && (index as usize) < count).then_some(index as usize)
}

fn majority_color(prev: &[i32], neighbors: &[[u32; 3]], index: usize) -> i32 {
    if prev[index] < 0 {
        return prev[index];
    }
    let mut cand = [prev[index], -1, -1, -1];
    let mut count = [1, 0, 0, 0];
    let mut n = 1usize;
    for edge in 0..3 {
        let Some(nb) = neighbor(neighbors, index, edge, prev.len()) else {
            continue;
        };
        let c = prev[nb];
        if c < 0 {
            continue;
        }
        let mut k = 0;
        while k < n && cand[k] != c {
            k += 1;
        }
        if k < n {
            count[k] += 1;
        } else if n < 4 {
            cand[n] = c;
            count[n] = 1;
            n += 1;
        }
    }
    let mut best = 0;
    for k in 1..n {
        if count[k] > count[best] {
            best = k;
        }
    }
    if count[best] > count[0] {
        cand[best]
    } else {
        prev[index]
    }
}

pub(crate) fn despeckle_triangle_colors(mesh: &IndexedTriangleSet, color: &mut [i32], passes: i32) {
    if passes <= 0 || color.len() != mesh.indices.len() {
        return;
    }
    let neighbors = build_face_neighbors(mesh.vertices.len(), &mesh.indices);
    if neighbors.len() != mesh.indices.len() {
        return;
    }
    for _ in 0..passes {
        let prev = color.to_vec();
        for (i, slot) in color.iter_mut().enumerate() {
            *slot = majority_color(&prev, &neighbors, i);
        }
    }
}

struct Components {
    component: Vec<i32>,
    faces: Vec<usize>,
    start: Vec<usize>,
    area: Vec<f32>,
}

fn flood_component(
    mesh: &IndexedTriangleSet,
    neighbors: &[[u32; 3]],
    color: &[i32],
    seed: usize,
    components: &mut Components,
) {
    let c = color[seed];
    let id = components.area.len();
    components.start.push(components.faces.len());
    components.area.push(0.0);
    components.component[seed] = id as i32;
    let mut stack = vec![seed];
    while let Some(f) = stack.pop() {
        components.faces.push(f);
        let t = mesh.indices[f];
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let cv = mesh.vertices[t[2] as usize];
        components.area[id] += 0.5 * norm(cross(sub(b, a), sub(cv, a)));
        for e in 0..3 {
            let Some(nb) = neighbor(neighbors, f, e, color.len()) else {
                continue;
            };
            if components.component[nb] >= 0 || color[nb] != c {
                continue;
            }
            components.component[nb] = id as i32;
            stack.push(nb);
        }
    }
}

fn merge_component(
    mesh: &IndexedTriangleSet,
    neighbors: &[[u32; 3]],
    color: &mut [i32],
    faces: &[usize],
) {
    let own = color[faces[0]];
    let mut weights: Vec<(i32, f32)> = Vec::new();
    for &f in faces {
        for e in 0..3 {
            let Some(nb) = neighbor(neighbors, f, e, color.len()) else {
                continue;
            };
            let c = color[nb];
            if c < 0 || c == own {
                continue;
            }
            let t = mesh.indices[f];
            let a = mesh.vertices[t[e] as usize];
            let b = mesh.vertices[t[(e + 1) % 3] as usize];
            let len = norm(sub(b, a));
            if let Some(existing) = weights.iter_mut().find(|w| w.0 == c) {
                existing.1 += len;
            } else {
                weights.push((c, len));
            }
        }
    }
    if weights.is_empty() {
        return;
    }
    let mut best = weights[0];
    for &weight in &weights[1..] {
        if weight.1 > best.1 {
            best = weight;
        }
    }
    for &f in faces {
        color[f] = best.0;
    }
}

pub(crate) fn merge_small_color_regions(
    mesh: &IndexedTriangleSet,
    color: &mut [i32],
    min_area_mm2: f32,
) {
    let n = mesh.indices.len();
    if min_area_mm2 <= 0.0 || color.len() != n {
        return;
    }
    let neighbors = build_face_neighbors(mesh.vertices.len(), &mesh.indices);
    if neighbors.len() != n {
        return;
    }
    let mut components = Components {
        component: vec![-1i32; n],
        faces: Vec::new(),
        start: Vec::new(),
        area: Vec::new(),
    };
    for seed in 0..n {
        if color[seed] >= 0 && components.component[seed] < 0 {
            flood_component(mesh, &neighbors, color, seed, &mut components);
        }
    }
    components.start.push(components.faces.len());
    let mut order: Vec<usize> = (0..components.area.len())
        .filter(|&id| components.area[id] < min_area_mm2)
        .collect();
    order.sort_by(|&l, &r| {
        components.area[l]
            .partial_cmp(&components.area[r])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for id in order {
        let begin = components.start[id];
        let end = components.start[id + 1];
        merge_component(mesh, &neighbors, color, &components.faces[begin..end]);
    }
}
