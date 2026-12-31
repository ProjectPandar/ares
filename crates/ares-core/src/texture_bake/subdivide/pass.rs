//! Subdivision pass and triangle rebuild (`TextureBakeSubdivide.cpp:55-290`).

use super::super::index::QuantizedPointMap;
use super::super::math::{add_d, scale_d};
use super::{SUBDIVIDE_GRADE, SubdivideWithinFn, VertStore, edge_len_sq, get_midpoint};

#[derive(Default)]
pub(super) struct PassResult {
    pub(super) indices: Vec<i32>,
    pub(super) face_excluded: Vec<u8>,
    pub(super) face_parent_id: Vec<i32>,
    pub(super) changed: bool,
    pub(super) capped: bool,
}

pub(super) struct PassRequest<'a, 'b> {
    pub(super) verts: &'a mut VertStore,
    pub(super) indices: &'a [i32],
    pub(super) max_edge_length: f64,
    pub(super) safety_cap: i32,
    pub(super) face_excluded: &'a [u8],
    pub(super) pos_canon_map: Option<&'a mut QuantizedPointMap>,
    pub(super) face_parent_id: &'a [i32],
    pub(super) within: Option<&'a SubdivideWithinFn<'b>>,
}

impl PassRequest<'_, '_> {
    fn key_of(&self, v: i32) -> i64 {
        if self.verts.canon.is_empty() {
            i64::from(v)
        } else {
            i64::from(self.verts.canon[v as usize])
        }
    }

    fn key_pair(&self, a: i32, b: i32) -> (i64, i64) {
        let u = self.key_of(a);
        let v = self.key_of(b);
        if u < v { (u, v) } else { (v, u) }
    }

    fn too_long(&self, a: i32, b: i32) -> bool {
        let max_sq = self.max_edge_length * self.max_edge_length;
        let len_sq = edge_len_sq(self.verts, a, b);
        if len_sq <= max_sq {
            return false;
        }
        let Some(within) = self.within else {
            return true;
        };
        let len = len_sq.sqrt();
        within(
            &scale_d(
                add_d(self.verts.pos[a as usize], self.verts.pos[b as usize]),
                0.5,
            ),
            0.5 * len + (len - self.max_edge_length) / SUBDIVIDE_GRADE,
        )
    }

    fn mark_wanted(&self, t: usize, want: &[u8], split_edges: &mut QuantizedPointMap) {
        let a = self.indices[t * 3];
        let b = self.indices[t * 3 + 1];
        let c = self.indices[t * 3 + 2];
        if want[t] & 1 != 0 {
            let (u, v) = self.key_pair(a, b);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
        if want[t] & 2 != 0 {
            let (u, v) = self.key_pair(b, c);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
        if want[t] & 4 != 0 {
            let (u, v) = self.key_pair(c, a);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
    }

    fn marked(&self, split_edges: &QuantizedPointMap, a: i32, b: i32) -> bool {
        let (u, v) = self.key_pair(a, b);
        split_edges.get_key(u, v, 0) != -1
    }

    fn split_unreached(
        &self,
        unreached: Vec<usize>,
        want: &[u8],
        split_edges: &mut QuantizedPointMap,
    ) -> Vec<usize> {
        let mut remaining = Vec::with_capacity(unreached.len());
        for t in unreached {
            let a = self.indices[t * 3];
            let b = self.indices[t * 3 + 1];
            let c = self.indices[t * 3 + 2];
            let reached = self.marked(split_edges, a, b)
                || self.marked(split_edges, b, c)
                || self.marked(split_edges, c, a);
            if reached {
                self.mark_wanted(t, want, split_edges);
            } else {
                remaining.push(t);
            }
        }
        remaining
    }

    fn unchanged(&self, capped: bool) -> PassResult {
        PassResult {
            indices: self.indices.to_vec(),
            face_excluded: self.face_excluded.to_vec(),
            face_parent_id: self.face_parent_id.to_vec(),
            changed: false,
            capped,
        }
    }

    pub(super) fn run(&mut self) -> PassResult {
        let tri_count = self.indices.len() / 3;
        let expect = (1usize << 16).max(tri_count);
        let mut mid_cache = QuantizedPointMap::new(1.0, expect);
        let mut split_edges = QuantizedPointMap::new(1.0, expect);

        let mut want = vec![0u8; tri_count];
        for (t, slot) in want.iter_mut().enumerate() {
            let a = self.indices[t * 3];
            let b = self.indices[t * 3 + 1];
            let c = self.indices[t * 3 + 2];
            *slot = u8::from(self.too_long(a, b))
                | (u8::from(self.too_long(b, c)) << 1)
                | (u8::from(self.too_long(c, a)) << 2);
        }
        let mut unreached = Vec::new();
        for t in 0..tri_count {
            if self.face_excluded.is_empty() || self.face_excluded[t] == 0 {
                self.mark_wanted(t, &want, &mut split_edges);
            } else if self.within.is_some() && want[t] != 0 {
                unreached.push(t);
            }
        }
        loop {
            let before = unreached.len();
            unreached = self.split_unreached(unreached, &want, &mut split_edges);
            if unreached.len() == before {
                break;
            }
        }
        if split_edges.size() == 0 {
            return self.unchanged(false);
        }

        let mut tri_marks = vec![0u8; tri_count];
        let mut predicted = 0usize;
        for (slot, tri) in tri_marks.iter_mut().zip(self.indices.as_chunks::<3>().0) {
            let m = u8::from(self.marked(&split_edges, tri[0], tri[1]))
                | (u8::from(self.marked(&split_edges, tri[1], tri[2])) << 1)
                | (u8::from(self.marked(&split_edges, tri[2], tri[0])) << 2);
            *slot = m;
            let n = usize::from(m & 1) + usize::from((m >> 1) & 1) + usize::from((m >> 2) & 1);
            predicted += if n == 0 { 1 } else { n + 1 };
        }
        if predicted > self.safety_cap as usize {
            return self.unchanged(true);
        }

        let mut out = PassResult {
            indices: vec![0; predicted * 3],
            face_excluded: if self.face_excluded.is_empty() {
                Vec::new()
            } else {
                vec![0; predicted]
            },
            face_parent_id: if self.face_parent_id.is_empty() {
                Vec::new()
            } else {
                vec![0; predicted]
            },
            changed: true,
            capped: false,
        };
        let mut emitter = Emitter {
            verts: self.verts,
            mid_cache: &mut mid_cache,
            pos_canon_map: self.pos_canon_map.take(),
            out: &mut out,
            wi: 0,
            fi: 0,
        };
        for (t, (&tri, &marks)) in self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&tri_marks)
            .enumerate()
        {
            let excl = if self.face_excluded.is_empty() {
                0
            } else {
                self.face_excluded[t]
            };
            let pid = if self.face_parent_id.is_empty() {
                0
            } else {
                self.face_parent_id[t]
            };
            emitter.triangle(tri, marks, (excl, pid));
        }
        out
    }
}

struct Emitter<'a> {
    verts: &'a mut VertStore,
    mid_cache: &'a mut QuantizedPointMap,
    pos_canon_map: Option<&'a mut QuantizedPointMap>,
    out: &'a mut PassResult,
    wi: usize,
    fi: usize,
}

impl Emitter<'_> {
    fn midpoint(&mut self, a: i32, b: i32) -> i32 {
        get_midpoint(
            self.verts,
            self.mid_cache,
            a,
            b,
            self.pos_canon_map.as_deref_mut(),
        )
    }

    fn emit(&mut self, faces: &[[i32; 3]]) {
        for face in faces {
            self.out.indices[self.wi..self.wi + 3].copy_from_slice(face);
            self.wi += 3;
        }
    }

    fn emit_face_data(&mut self, excl: u8, pid: i32, times: usize) {
        for _ in 0..times {
            if !self.out.face_excluded.is_empty() {
                self.out.face_excluded[self.fi] = excl;
            }
            if !self.out.face_parent_id.is_empty() {
                self.out.face_parent_id[self.fi] = pid;
            }
            self.fi += 1;
        }
    }

    fn triangle(&mut self, tri: [i32; 3], marks: u8, meta: (u8, i32)) {
        let [a, b, c] = tri;
        let s_ab = marks & 1 != 0;
        let s_bc = marks & 2 != 0;
        let s_ca = marks & 4 != 0;
        let n = usize::from(s_ab) + usize::from(s_bc) + usize::from(s_ca);
        let (faces, count): (Vec<[i32; 3]>, usize) = if n == 0 {
            (vec![tri], 1)
        } else if n == 3 {
            let m_ab = self.midpoint(a, b);
            let m_bc = self.midpoint(b, c);
            let m_ca = self.midpoint(c, a);
            (
                vec![
                    [a, m_ab, m_ca],
                    [m_ab, b, m_bc],
                    [m_ca, m_bc, c],
                    [m_ab, m_bc, m_ca],
                ],
                4,
            )
        } else if n == 1 {
            let faces = if s_ab {
                let m = self.midpoint(a, b);
                [[a, m, c], [m, b, c]]
            } else if s_bc {
                let m = self.midpoint(b, c);
                [[a, b, m], [a, m, c]]
            } else {
                let m = self.midpoint(c, a);
                [[a, b, m], [m, b, c]]
            };
            (faces.to_vec(), 2)
        } else {
            self.two_marks(tri, (s_ab, s_bc))
        };
        self.emit(&faces);
        self.emit_face_data(meta.0, meta.1, count);
    }

    fn two_marks(&mut self, tri: [i32; 3], flags: (bool, bool)) -> (Vec<[i32; 3]>, usize) {
        let [a, b, c] = tri;
        let (s_ab, s_bc) = flags;
        let faces = if !s_ab {
            let m_bc = self.midpoint(b, c);
            let m_ca = self.midpoint(c, a);
            [[a, b, m_bc], [a, m_bc, m_ca], [c, m_ca, m_bc]]
        } else if !s_bc {
            let m_ab = self.midpoint(a, b);
            let m_ca = self.midpoint(c, a);
            [[a, m_ab, m_ca], [m_ab, b, c], [m_ab, c, m_ca]]
        } else {
            let m_ab = self.midpoint(a, b);
            let m_bc = self.midpoint(b, c);
            [[b, m_bc, m_ab], [a, m_ab, m_bc], [a, m_bc, c]]
        };
        (faces.to_vec(), 3)
    }
}
