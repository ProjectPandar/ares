//! Vertex-face slot lists and crease edge records (`TextureBakeDecimate.cpp:156-235`).

pub(super) struct VfSlots {
    pub(super) head: Vec<i32>,
    pub(super) count: Vec<i32>,
    pub(super) slot_face: Vec<i32>,
    pub(super) slot_vert: Vec<i32>,
    pub(super) slot_next: Vec<i32>,
    pub(super) slot_prev: Vec<i32>,
    pub(super) face_slot: Vec<i32>,
}

impl VfSlots {
    pub(super) fn link_slot(&mut self, s: i32, f: usize, v: i32) {
        self.slot_vert[s as usize] = v;
        self.slot_face[s as usize] = f as i32;
        let head = self.head[v as usize];
        self.slot_next[s as usize] = head;
        self.slot_prev[s as usize] = -1;
        if head >= 0 {
            self.slot_prev[head as usize] = s;
        }
        self.head[v as usize] = s;
        self.face_slot[s as usize] = s;
        self.count[v as usize] += 1;
    }

    pub(super) fn unlink(&mut self, s: i32) {
        let p = self.slot_prev[s as usize];
        let nx = self.slot_next[s as usize];
        let v = self.slot_vert[s as usize];
        if p >= 0 {
            self.slot_next[p as usize] = nx;
        } else {
            self.head[v as usize] = nx;
        }
        if nx >= 0 {
            self.slot_prev[nx as usize] = p;
        }
        self.count[v as usize] -= 1;
    }

    pub(super) fn move_slot(&mut self, s: i32, nv: i32) {
        self.unlink(s);
        self.slot_next[s as usize] = self.head[nv as usize];
        self.slot_prev[s as usize] = -1;
        if self.head[nv as usize] >= 0 {
            let h = self.head[nv as usize] as usize;
            self.slot_prev[h] = s;
        }
        self.head[nv as usize] = s;
        self.slot_vert[s as usize] = nv;
        self.count[nv as usize] += 1;
    }
}

pub(super) fn empty_slots() -> VfSlots {
    VfSlots {
        head: Vec::new(),
        count: Vec::new(),
        slot_face: Vec::new(),
        slot_vert: Vec::new(),
        slot_next: Vec::new(),
        slot_prev: Vec::new(),
        face_slot: Vec::new(),
    }
}

pub(super) struct EdgeRec {
    pub(super) va: i32,
    pub(super) vb: i32,
    pub(super) f0: i32,
    pub(super) f1: i32,
    pub(super) count: u8,
}

pub(super) fn record_edge(
    edges: &mut Vec<EdgeRec>,
    ei: i32,
    inserted: bool,
    f: usize,
    ends: [i32; 2],
) {
    if inserted {
        edges.push(EdgeRec {
            va: ends[0],
            vb: ends[1],
            f0: f as i32,
            f1: -1,
            count: 1,
        });
        return;
    }
    let rec = &mut edges[ei as usize];
    if rec.count == 1 {
        rec.f1 = f as i32;
        rec.count = 2;
    } else {
        rec.count = 3;
    }
}
