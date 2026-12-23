//! Point insertion and Delaunay legalization
//! (`Triangulation_2.h:1298-1510`, `Triangulation_data_structure_2.h:953-981`,
//! `Constrained_Delaunay_triangulation_2.h:775-865`).

use super::super::cdt2::{incircle_sign, orient_sign};
use super::{CCW, CW, Cdt, Edge, INF};

enum Locate {
    Outside(usize),
    Face(usize),
    Edge(usize),
    Vertex,
}

impl Cdt<'_> {
    pub(super) fn seed(&mut self, third: usize) {
        // The finite triangle and its three neighbors after the
        // dimension increase (Triangulation_data_structure_2.h:1026).
        // Slots 2 and 5 are the initial free list.
        let ccw = orient_sign(self.points, 0, 1, third) > 0;
        let mut faces = [[1, INF, third], [0, 1, third], [INF, 0, third], [1, 0, INF]];
        if !ccw {
            for face in &mut faces {
                face.swap(0, 1);
            }
        }
        self.faces = vec![None; 6];
        self.free = vec![2, 5];
        for (slot, face) in [(0, faces[0]), (1, faces[1]), (3, faces[2]), (4, faces[3])] {
            self.write(slot, face);
        }
        // Vertex faces after insert_dim_up, as CGAL leaves them.
        self.set_vface(0, 1);
        self.set_vface(1, 0);
        self.set_vface(third, 0);
        self.set_vface(INF, 0);
    }

    /// Split a face as in Triangulation_data_structure_2.h:953-981.
    fn split(&mut self, slot: usize, v: usize) {
        let [a, b, c] = self.face(slot);
        self.write(slot, [v, b, c]);
        self.set_vface(v, slot);
        self.create([a, v, c]);
        let second = self.create([a, b, v]);
        if self.vface_of(a) == Some(slot) {
            self.set_vface(a, second);
        }
    }

    pub(super) fn flip(&mut self, (a, b): Edge) -> Edge {
        let (f, i) = self.left[&(a, b)];
        let (g, j) = self.left[&(b, a)];
        let (mut left, mut right) = (self.face(f), self.face(g));
        let v_cw = left[CW[i]];
        let v_ccw = left[CCW[i]];
        let (c, d) = (left[i], right[j]);
        left[(i + 2) % 3] = d;
        right[(j + 2) % 3] = c;
        self.write(f, left);
        self.write(g, right);
        if self.vface_of(v_cw) == Some(f) {
            self.set_vface(v_cw, g);
        }
        if self.vface_of(v_ccw) == Some(g) {
            self.set_vface(v_ccw, f);
        }
        (c, d)
    }

    fn locate_steps(&self, c: usize, prev: usize, first: bool) -> Option<&'static [usize]> {
        if first {
            return Some(&[2, 0, 1]);
        }
        if self.neighbor(c, 0)?.0 == prev {
            return Some(&[2, 1]);
        }
        if self.neighbor(c, 1)?.0 == prev {
            return Some(&[2, 0]);
        }
        Some(&[1, 0])
    }

    fn locate(&self, v: usize) -> Option<Locate> {
        let inf_face = self.vface_of(INF)?;
        let inf_index = self.face(inf_face).iter().position(|&x| x == INF)?;
        let mut c = self.neighbor(inf_face, inf_index)?.0;
        let mut prev = usize::MAX;
        let mut first = true;
        loop {
            let face = self.face(c);
            if face.contains(&INF) {
                return Some(Locate::Outside(c));
            }
            let edge_sides = super::sides(face);
            let steps = self.locate_steps(c, prev, first)?;
            let next = steps.iter().copied().find(|&side| {
                let (a, b) = edge_sides[side];
                orient_sign(self.points, a, b, v) < 0
            });
            if let Some(side) = next {
                prev = c;
                c = self.neighbor(c, side)?.0;
                first = false;
                continue;
            }
            let o0 = orient_sign(self.points, face[0], face[1], v);
            let o1 = orient_sign(self.points, face[1], face[2], v);
            let o2 = orient_sign(self.points, face[2], face[0], v);
            let zeros = usize::from(o0 == 0) + usize::from(o1 == 0) + usize::from(o2 == 0);
            return Some(match zeros {
                0 => Locate::Face(c),
                1 => Locate::Edge(c),
                _ => Locate::Vertex,
            });
        }
    }

    fn insert_inside(&mut self, slot: usize, v: usize, signs: [i32; 3]) -> Option<()> {
        let mut zeros = signs.iter().enumerate().filter(|&(_, &s)| s == 0);
        if let Some((i, _)) = zeros.next() {
            let (a, b) = super::sides(self.face(slot))[i];
            if zeros.next().is_some() || self.fixed.contains(&super::key((a, b))) {
                return None;
            }
            self.split(slot, v);
            self.flip((a, b));
        } else {
            self.split(slot, v);
        }
        self.flip_around(v);
        Some(())
    }

    fn insert_outside(&mut self, f: usize, v: usize) -> Option<()> {
        let mut ccwlist = Vec::new();
        let mut fc = f;
        for _ in 0..self.faces.len() {
            let i = self.face(fc).iter().position(|&x| x == INF)?;
            fc = self.neighbor(fc, CW[i])?.0;
            let li = self.face(fc).iter().position(|&x| x == INF)?;
            let q = self.face(fc)[CCW[li]];
            let r = self.face(fc)[CW[li]];
            if orient_sign(self.points, v, q, r) > 0 {
                ccwlist.push(fc);
            } else {
                break;
            }
        }
        let mut cwlist = Vec::new();
        let mut fc = f;
        for _ in 0..self.faces.len() {
            let i = self.face(fc).iter().position(|&x| x == INF)?;
            fc = self.neighbor(fc, CCW[i])?.0;
            let li = self.face(fc).iter().position(|&x| x == INF)?;
            let q = self.face(fc)[CCW[li]];
            let r = self.face(fc)[CW[li]];
            if orient_sign(self.points, v, q, r) > 0 {
                cwlist.push(fc);
            } else {
                break;
            }
        }
        self.split(f, v);
        for fh in ccwlist {
            let i = self.face(fh).iter().position(|&x| x == INF)?;
            let side = super::sides(self.face(fh))[CCW[i]];
            self.flip(side);
        }
        for fh in cwlist {
            let i = self.face(fh).iter().position(|&x| x == INF)?;
            let side = super::sides(self.face(fh))[CW[i]];
            self.flip(side);
        }
        let mut fc = self.vface_of(v)?;
        for _ in 0..self.faces.len() {
            if self.face(fc).contains(&INF) {
                self.set_vface(INF, fc);
                break;
            }
            let i = self.face(fc).iter().position(|&x| x == v)?;
            fc = self.neighbor(fc, CCW[i])?.0;
        }
        self.flip_around(v);
        Some(())
    }

    pub(super) fn insert(&mut self, v: usize) -> Option<()> {
        match self.locate(v)? {
            Locate::Outside(f) => self.insert_outside(f, v),
            Locate::Face(slot) => {
                let signs =
                    super::sides(self.face(slot)).map(|(a, b)| orient_sign(self.points, a, b, v));
                self.insert_inside(slot, v, signs)
            }
            Locate::Edge(slot) => {
                let signs =
                    super::sides(self.face(slot)).map(|(a, b)| orient_sign(self.points, a, b, v));
                self.insert_inside(slot, v, signs)
            }
            Locate::Vertex => None,
        }
    }

    pub(super) fn is_flipable(&self, slot: usize, i: usize) -> bool {
        let Some((neighbor, j)) = self.neighbor(slot, i) else {
            return false;
        };
        let face = self.face(slot);
        let other = self.face(neighbor);
        if face.contains(&INF) || other.contains(&INF) {
            return false;
        }
        if self.fixed.contains(&super::key(super::sides(face)[i])) {
            return false;
        }
        let (a, b) = super::sides(face)[i];
        let c = face[i];
        let d = other[j];
        let sign = incircle_sign(self.points, a, b, c, d);
        sign > 0 || (sign == 0 && self.perturb(a, b, c, d))
    }

    // Triangulation_2.h:3604-3628. On a circle the largest point's
    // coefficient is positive exactly when it lies on the old diagonal.
    fn perturb(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        let points = self.points;
        let greater = |i, j| if points[i] > points[j] { i } else { j };
        points[greater(a, b)] > points[greater(c, d)]
    }

    fn non_recursive_propagating_flip(&mut self, f: usize, i: usize) {
        let vp = self.face(f)[i];
        let mut edges = vec![(f, i)];
        while let Some((slot, side)) = edges.pop() {
            let Some((neighbor, _)) = self.neighbor(slot, side) else {
                continue;
            };
            let edge = super::sides(self.face(slot))[side];
            self.flip(edge);
            if self.is_flipable(slot, side) {
                edges.push((slot, side));
            }
            let next = self
                .face(neighbor)
                .iter()
                .position(|&v| v == vp)
                .expect("opposite vertex");
            if self.is_flipable(neighbor, next) {
                edges.push((neighbor, next));
            }
        }
    }

    fn propagating_flip(&mut self, f: usize, i: usize, depth: usize) {
        if !self.is_flipable(f, i) {
            return;
        }
        if depth == 100 {
            self.non_recursive_propagating_flip(f, i);
            return;
        }
        let (neighbor, _) = self.neighbor(f, i).expect("flip neighbor");
        let edge = super::sides(self.face(f))[i];
        self.flip(edge);
        self.propagating_flip(f, i, depth + 1);
        let v = self.face(f)[i];
        let next = self
            .face(neighbor)
            .iter()
            .position(|&x| x == v)
            .expect("opposite vertex");
        self.propagating_flip(neighbor, next, depth + 1);
    }

    fn flip_around(&mut self, va: usize) {
        let mut f = self.vface_of(va).expect("inserted vertex face");
        let start = f;
        loop {
            let i = self
                .face(f)
                .iter()
                .position(|&x| x == va)
                .expect("vertex on face");
            let next = self.neighbor(f, CCW[i]).expect("next face").0;
            self.propagating_flip(f, i, 0);
            f = next;
            if f == start {
                break;
            }
        }
    }
}
