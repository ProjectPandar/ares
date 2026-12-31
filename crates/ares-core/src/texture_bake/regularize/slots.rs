//! Intrusive vertex-to-triangle corner lists (`TextureBakeRegularize.cpp:24-55`).

#[derive(Default)]
pub(super) struct SlotLists {
    pub(super) head: Vec<i32>,
    pub(super) next: Vec<i32>,
    pub(super) prev: Vec<i32>,
}

impl SlotLists {
    pub(super) fn init(&mut self, vertex_count: usize, slot_count: usize) {
        self.head.clear();
        self.head.resize(vertex_count, -1);
        self.next.clear();
        self.next.resize(slot_count, -1);
        self.prev.clear();
        self.prev.resize(slot_count, -1);
    }

    pub(super) fn link(&mut self, s: i32, corners: &[i32]) {
        let v = corners[s as usize] as usize;
        let h = self.head[v];
        self.prev[s as usize] = -1;
        self.next[s as usize] = h;
        if h != -1 {
            self.prev[h as usize] = s;
        }
        self.head[v] = s;
    }

    pub(super) fn unlink(&mut self, s: i32, corners: &[i32]) {
        let p = self.prev[s as usize];
        let n = self.next[s as usize];
        if p != -1 {
            self.next[p as usize] = n;
        } else {
            self.head[corners[s as usize] as usize] = n;
        }
        if n != -1 {
            self.prev[n as usize] = p;
        }
    }
}
