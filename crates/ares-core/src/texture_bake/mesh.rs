//! `TextureBakeMesh.cpp`: indexed mesh ↔ triangle soup (`TextureBakeMesh.hpp:14-78`).

use std::collections::HashMap;

use super::index::{TriSoup, WELD_GRID_GEOMETRY};
use super::math::{Vec3f, cross_f, norm_f, normalize_f, sub_f};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexedTriangleSet {
    pub vertices: Vec<Vec3f>,
    pub indices: Vec<[u32; 3]>,
}

/// `to_soup` (`TextureBakeMesh.cpp:14-44`).
#[must_use]
pub fn to_soup(its: &IndexedTriangleSet, face_excluded: &[u8]) -> TriSoup {
    let n = its.indices.len();
    let mut out = TriSoup {
        pos: vec![[0.0; 3]; n * 3],
        nrm: vec![[0.0; 3]; n * 3],
        exclude_weight: if face_excluded.len() == n {
            vec![0.0; n * 3]
        } else {
            Vec::new()
        },
    };
    for (t, tri) in its.indices.iter().enumerate() {
        let a = its.vertices[tri[0] as usize];
        let b = its.vertices[tri[1] as usize];
        let c = its.vertices[tri[2] as usize];
        let raw = cross_f(sub_f(b, a), sub_f(c, a));
        let len = norm_f(raw);
        let nrm = if len > 0.0 {
            normalize_f(raw)
        } else {
            [0.0, 0.0, 1.0]
        };
        out.pos[t * 3] = a;
        out.pos[t * 3 + 1] = b;
        out.pos[t * 3 + 2] = c;
        out.nrm[t * 3] = nrm;
        out.nrm[t * 3 + 1] = nrm;
        out.nrm[t * 3 + 2] = nrm;
        if !out.exclude_weight.is_empty() {
            let w = f32::from(u8::from(face_excluded[t] != 0));
            out.exclude_weight[t * 3] = w;
            out.exclude_weight[t * 3 + 1] = w;
            out.exclude_weight[t * 3 + 2] = w;
        }
    }
    out
}

/// `to_indexed_triangle_set` (`TextureBakeMesh.cpp:46-77`): welds at the geometry grid,
/// drops zero-area corners, and optionally carries per-face colours.
#[must_use]
pub fn to_indexed_triangle_set(
    soup: &TriSoup,
    mut face_color: Option<&mut Vec<i32>>,
) -> IndexedTriangleSet {
    let n = soup.pos.len();
    let mut out = IndexedTriangleSet {
        vertices: Vec::with_capacity(n),
        indices: Vec::with_capacity(n / 3),
    };
    let mut map: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut id = Vec::with_capacity(n);
    for p in &soup.pos {
        let key = (
            (f64::from(p[0]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
            (f64::from(p[1]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
            (f64::from(p[2]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
        );
        let vertex = *map.entry(key).or_insert_with(|| {
            let index = out.vertices.len() as i32;
            out.vertices.push(*p);
            index
        });
        id.push(vertex);
    }
    let track_color = face_color.as_ref().is_some_and(|colors| !colors.is_empty());
    let mut kept_color = Vec::new();
    for t in (0..n.saturating_sub(2)).step_by(3) {
        if id[t] == id[t + 1] || id[t + 1] == id[t + 2] || id[t] == id[t + 2] {
            continue;
        }
        out.indices
            .push([id[t] as u32, id[t + 1] as u32, id[t + 2] as u32]);
        if track_color {
            let source = t / 3;
            let color = face_color
                .as_ref()
                .and_then(|colors| colors.get(source).copied())
                .unwrap_or(-1);
            kept_color.push(color);
        }
    }
    if track_color && let Some(colors) = face_color.as_deref_mut() {
        *colors = kept_color;
    }
    out
}
