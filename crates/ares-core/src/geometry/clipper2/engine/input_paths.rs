// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.
use super::*;

impl ClipperBase {
    pub fn reserve_vertices(&mut self, additional: usize) {
        self.vertex_arena.reserve(additional);
    }

    /// `clipper.engine.cpp:637–742,862–866`: preserve the input and minima walks.
    pub fn add_paths(&mut self, paths: &Paths64, polytype: PathType, is_open: bool) {
        self.has_open_paths |= is_open;
        self.minima_list_sorted = false;
        self.vertex_arena.reserve(paths.iter().map(Vec::len).sum());
        for path in paths {
            self.add_input_path_iter(path.iter().copied(), polytype, is_open);
        }
    }

    pub fn add_path_points(
        &mut self,
        points: impl IntoIterator<Item = Point64>,
        polytype: PathType,
        is_open: bool,
    ) {
        self.has_open_paths |= is_open;
        self.minima_list_sorted = false;
        self.add_input_path_iter(points, polytype, is_open);
    }

    // AddPaths_:647–676, including the unadjusted count after closing-duplicate removal.
    fn add_input_path_iter(
        &mut self,
        points: impl IntoIterator<Item = Point64>,
        polytype: PathType,
        is_open: bool,
    ) {
        let start = self.vertex_arena.len();
        let mut previous: Option<usize> = None;
        let mut count = 0;
        for point in points {
            let next_idx = idx_u32(self.vertex_arena.len());
            match previous {
                Some(prev) if self.vertex_arena[prev].pt == point => continue,
                Some(prev) => self.vertex_arena[prev].next = next_idx,
                None => {}
            }
            let mut vertex = Vertex::new(point);
            vertex.prev = previous.map_or(NONE, idx_u32);
            previous = Some(next_idx as usize);
            self.vertex_arena.push(vertex);
            count += 1;
        }
        let Some(mut previous) = previous else {
            return;
        };
        if self.vertex_arena[previous].prev == NONE {
            self.vertex_arena.truncate(start);
            return;
        }
        if !is_open && self.vertex_arena[previous].pt == self.vertex_arena[start].pt {
            previous = self.vertex_arena[previous].prev as usize;
        }
        self.vertex_arena[previous].next = idx_u32(start);
        self.vertex_arena[start].prev = idx_u32(previous);
        if count < 2 || (count == 2 && !is_open) {
            return;
        }
        let Some(direction) = self.initial_input_direction(start, polytype, is_open) else {
            return;
        };
        self.mark_input_extrema(start, direction, polytype, is_open);
    }

    // AddPaths_:678–702, first nonhorizontal direction and open-start flags.
    fn initial_input_direction(
        &mut self,
        start: usize,
        polytype: PathType,
        is_open: bool,
    ) -> Option<bool> {
        if is_open {
            let mut current = self.vertex_arena[start].next as usize;
            while current != start
                && self.vertex_arena[current].pt.y == self.vertex_arena[start].pt.y
            {
                current = self.vertex_arena[current].next as usize;
            }
            let going_up = self.vertex_arena[current].pt.y <= self.vertex_arena[start].pt.y;
            if going_up {
                self.vertex_arena[start].flags = VertexFlags::OPEN_START;
                self.add_loc_min(start, polytype, true);
            } else {
                self.vertex_arena[start].flags = VertexFlags::OPEN_START | VertexFlags::LOCAL_MAX;
            }
            return Some(going_up);
        }
        let mut previous = self.vertex_arena[start].prev as usize;
        while previous != start && self.vertex_arena[previous].pt.y == self.vertex_arena[start].pt.y
        {
            previous = self.vertex_arena[previous].prev as usize;
        }
        if previous == start {
            return None;
        }
        Some(self.vertex_arena[previous].pt.y > self.vertex_arena[start].pt.y)
    }

    // AddPaths_:704–742, same linked walk and final open/closed extremum.
    fn mark_input_extrema(
        &mut self,
        start: usize,
        mut going_up: bool,
        polytype: PathType,
        is_open: bool,
    ) {
        let original_direction = going_up;
        let mut previous = start;
        let mut current = self.vertex_arena[start].next as usize;
        while current != start {
            if self.vertex_arena[current].pt.y > self.vertex_arena[previous].pt.y && going_up {
                self.vertex_arena[previous].flags |= VertexFlags::LOCAL_MAX;
                going_up = false;
            } else if self.vertex_arena[current].pt.y < self.vertex_arena[previous].pt.y
                && !going_up
            {
                going_up = true;
                self.add_loc_min(previous, polytype, is_open);
            }
            previous = current;
            current = self.vertex_arena[current].next as usize;
        }
        if is_open {
            self.vertex_arena[previous].flags |= VertexFlags::OPEN_END;
            if going_up {
                self.vertex_arena[previous].flags |= VertexFlags::LOCAL_MAX;
            } else {
                self.add_loc_min(previous, polytype, true);
            }
        } else if going_up != original_direction {
            if original_direction {
                self.add_loc_min(previous, polytype, false);
            } else {
                self.vertex_arena[previous].flags |= VertexFlags::LOCAL_MAX;
            }
        }
    }

    // clipper.engine.cpp:75–83,812–818: stable source comparator, no added keys.
    pub fn sort_minima_list(&mut self) {
        if self.minima_list_sorted {
            return;
        }
        let vertices = &self.vertex_arena;
        self.minima_list.sort_by(|a, b| {
            let a = vertices[a.vertex as usize].pt;
            let b = vertices[b.vertex as usize].pt;
            if a.y != b.y {
                b.y.cmp(&a.y)
            } else {
                a.x.cmp(&b.x)
            }
        });
        self.minima_list_sorted = true;
    }
}
