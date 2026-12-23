//! Constraint insertion and hole retriangulation
//! (`Constrained_triangulation_2.h:798-884,902-995,1412-1446,1581-1682`).

use super::super::cdt2::orient_sign;
use super::{CCW, CW, Cdt, Edge, FaceEdge, INF, Point, key, sides};

type CrossedFaces = (Vec<usize>, Vec<FaceEdge>, Vec<FaceEdge>, usize);

fn between(p: Point, q: Point, r: Point) -> bool {
    if p[0] == r[0] {
        (p[1] < q[1] && q[1] < r[1]) || (p[1] > q[1] && q[1] > r[1])
    } else {
        (p[0] < q[0] && q[0] < r[0]) || (p[0] > q[0] && q[0] > r[0])
    }
}

impl Cdt<'_> {
    fn initial_face(&self, va: usize, vb: usize) -> Option<usize> {
        let start = self.vface_of(va)?;
        let mut slot = start;
        loop {
            let face = self.face(slot);
            let k = face.iter().position(|&x| x == va)?;
            let cw = face[CW[k]];
            let ccw = face[CCW[k]];
            if cw != INF
                && orient_sign(self.points, va, vb, cw) > 0
                && (ccw == INF || orient_sign(self.points, va, vb, ccw) <= 0)
            {
                return Some(slot);
            }
            slot = self.neighbor(slot, CCW[k])?.0;
            if slot == start {
                return None;
            }
        }
    }

    /// Walk `incident_edges(va)` from `va->face()` as
    /// Triangulation_2.h:1131-1174 does.
    fn includes_edge(&self, va: usize, vb: usize) -> Option<(usize, usize, usize)> {
        let start = self.vface_of(va)?;
        let mut slot = start;
        loop {
            let face = self.face(slot);
            let i = face.iter().position(|&x| x == va)?;
            let side = CCW[i];
            let v = face[3 - i - side];
            if v != INF && v == vb {
                return Some((vb, slot, side));
            }
            if v != INF
                && orient_sign(self.points, va, vb, v) == 0
                && between(self.points[va], self.points[v], self.points[vb])
            {
                return Some((v, slot, side));
            }
            slot = self.neighbor(slot, CCW[i])?.0;
            if slot == start {
                return None;
            }
        }
    }

    fn find_intersected_faces(&self, va: usize, vb: usize) -> Option<CrossedFaces> {
        let start = self.initial_face(va, vb)?;
        let face = self.face(start);
        let k = face.iter().position(|&x| x == va)?;
        if self.fixed.contains(&key(sides(face)[k])) {
            return None;
        }
        let left = self.neighbor(start, CCW[k])?;
        let right = self.neighbor(start, CW[k])?;
        let mut ab = vec![left];
        let mut ba = vec![right];
        let mut intersected = vec![start];
        let (mut current, mut ind) = self.neighbor(start, k)?;
        let vi;
        loop {
            let face = self.face(current);
            let vertex = face[ind];
            if vertex == vb {
                vi = vb;
                break;
            }
            let orient = orient_sign(self.points, va, vb, vertex);
            if orient == 0 {
                vi = vertex;
                break;
            }
            let (cross, other) = if orient > 0 {
                (CCW[ind], CW[ind])
            } else {
                (CW[ind], CCW[ind])
            };
            if self.fixed.contains(&key(sides(face)[cross])) {
                return None;
            }
            let boundary = self.neighbor(current, other)?;
            intersected.insert(0, current);
            if orient > 0 {
                ab.push(boundary);
            } else {
                ba.insert(0, boundary);
            }
            let next = self.neighbor(current, cross)?;
            current = next.0;
            ind = next.1;
        }
        intersected.insert(0, current);
        ab.push(self.neighbor(current, CW[ind])?);
        ba.insert(0, self.neighbor(current, CCW[ind])?);
        Some((intersected, ab, ba, vi))
    }

    fn triangulate_half_hole(
        &mut self,
        list: &mut Vec<FaceEdge>,
        new_edges: &mut Vec<FaceEdge>,
    ) -> Option<()> {
        let first_edge = *list.first()?;
        let va = self.face(first_edge.0)[CCW[first_edge.1]];
        let mut current = 0usize;
        let mut next = 1usize;
        loop {
            let (mut n1, mut ind1) = list[current];
            if let Some((n, _)) = self.neighbor(n1, ind1) {
                let v = self.face(n1)[CW[ind1]];
                let j = self.face(n).iter().position(|&x| x == v)?;
                let ind = CW[j];
                let (nn, mirror) = self.neighbor(n, ind)?;
                n1 = nn;
                ind1 = mirror;
            }
            let (mut n2, mut ind2) = list[next];
            if let Some((n, _)) = self.neighbor(n2, ind2) {
                let v = self.face(n2)[CW[ind2]];
                let j = self.face(n).iter().position(|&x| x == v)?;
                let ind = CW[j];
                let (nn, mirror) = self.neighbor(n, ind)?;
                n2 = nn;
                ind2 = mirror;
            }
            let first = self.face(n1);
            let second = self.face(n2);
            let v0 = first[CCW[ind1]];
            let v1 = first[CW[ind1]];
            let v2 = second[CW[ind2]];
            if orient_sign(self.points, v0, v1, v2) < 0 {
                let new_face = self.create([v0, v2, v1]);
                new_edges.push((new_face, 2));
                self.set_vface(v0, new_face);
                self.set_vface(v1, new_face);
                self.set_vface(v2, new_face);
                list[current] = (new_face, 2);
                list.remove(next);
                current -= usize::from(v0 != va);
                next = current + 1;
            } else {
                current += 1;
                next = current + 1;
            }
            if next >= list.len() {
                break;
            }
        }
        Some(())
    }

    fn triangulate_hole(
        &mut self,
        intersected: &[usize],
        ab: &mut Vec<FaceEdge>,
        ba: &mut Vec<FaceEdge>,
    ) -> Option<()> {
        if ab.is_empty() {
            return Some(());
        }
        let mut new_edges = Vec::new();
        self.triangulate_half_hole(ab, &mut new_edges)?;
        self.triangulate_half_hole(ba, &mut new_edges)?;
        let fl = ab.first()?.0;
        let fr = ba.first()?.0;
        let diagonal = sides(self.face(fl))[2];
        self.fixed.insert(key(diagonal));
        if self.neighbor(fl, 2) != Some((fr, 2)) || self.neighbor(fr, 2) != Some((fl, 2)) {
            return None;
        }
        for &slot in intersected {
            self.delete(slot);
        }
        self.propagating_flip_edges(&new_edges);
        Some(())
    }

    pub(super) fn constrain(&mut self, (va, vb): Edge) -> Option<()> {
        if va == vb {
            return Some(());
        }
        let mut stack = vec![(va, vb)];
        while let Some((a, b)) = stack.pop() {
            self.constrain_edge(a, b, &mut stack)?;
        }
        Some(())
    }

    fn constrain_edge(&mut self, a: usize, b: usize, stack: &mut Vec<Edge>) -> Option<()> {
        if let Some((vi, fr, i)) = self.includes_edge(a, b) {
            let edge = sides(self.face(fr))[i];
            if !self.fixed.insert(key(edge)) {
                return None;
            }
            if vi != b {
                stack.push((vi, b));
            }
            return Some(());
        }
        let (intersected, mut ab, mut ba, vi) = self.find_intersected_faces(a, b)?;
        self.triangulate_hole(&intersected, &mut ab, &mut ba)?;
        if vi != b {
            stack.push((vi, b));
        }
        Some(())
    }
}
