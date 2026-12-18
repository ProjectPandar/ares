//! `ConflictChecker.cpp::RasterizationImpl`, `find_inter_of_lines`,
//! and `line_intersect`; `Line.cpp:73–92` owns collinear overlap.
use crate::geometry::{CoordinateScale, Line};

pub(super) struct OwnedLine {
    pub(super) line: Line,
    pub(super) min_x: i64,
    pub(super) max_x: i64,
    pub(super) min_y: i64,
    pub(super) max_y: i64,
    pub(super) owner: usize,
    pub(super) support: bool,
}

impl OwnedLine {
    #[inline]
    pub(super) fn new(line: Line, owner: usize, support: bool) -> Self {
        let (ax, ay) = (line.a.x(), line.a.y());
        let (bx, by) = (line.b.x(), line.b.y());
        Self {
            line,
            min_x: ax.min(bx),
            max_x: ax.max(bx),
            min_y: ay.min(by),
            max_y: ay.max(by),
            owner,
            support,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct BucketEntry {
    generation: u32,
    slot: u32,
    key: (i64, i64),
}

#[derive(Default)]
pub(super) struct GridScratch {
    buckets: Vec<BucketEntry>,
    cell_vecs: Vec<Vec<usize>>,
    cells: Vec<(i64, i64)>,
    used_cells: usize,
    generation: u32,
}

impl GridScratch {
    fn reset(&mut self, min_buckets: usize) {
        let needed = (min_buckets * 2).max(256).next_power_of_two();
        if self.buckets.len() < needed {
            self.buckets.clear();
            self.buckets.resize(needed, BucketEntry::default());
            self.generation = 1;
        } else if self.generation == u32::MAX {
            self.buckets.fill(BucketEntry::default());
            self.generation = 1;
        } else {
            self.generation += 1;
        }
        self.used_cells = 0;
    }

    #[inline]
    fn alloc_slot(&mut self) -> usize {
        let slot = self.used_cells;
        self.used_cells += 1;
        if slot == self.cell_vecs.len() {
            self.cell_vecs.push(Vec::with_capacity(4));
        } else {
            self.cell_vecs[slot].clear();
        }
        slot
    }

    #[inline]
    fn cell_mut(&mut self, key: (i64, i64)) -> &mut Vec<usize> {
        if (self.used_cells + 1) * 2 > self.buckets.len() {
            self.grow();
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_cell(key) & mask;
        loop {
            let entry = self.buckets[idx];
            if entry.generation != self.generation {
                let slot = self.alloc_slot();
                self.buckets[idx] = BucketEntry {
                    generation: self.generation,
                    slot: slot as u32,
                    key,
                };
                return &mut self.cell_vecs[slot];
            }
            if entry.key == key {
                return &mut self.cell_vecs[entry.slot as usize];
            }
            idx = (idx + 1) & mask;
        }
    }

    #[cold]
    fn grow(&mut self) {
        let new_cap = (self.buckets.len() * 2).max(256);
        let old = std::mem::replace(&mut self.buckets, vec![BucketEntry::default(); new_cap]);
        let old_gen = self.generation;
        self.generation = 1;
        let mask = new_cap - 1;
        for entry in old {
            if entry.generation != old_gen {
                continue;
            }
            let mut idx = hash_cell(entry.key) & mask;
            while self.buckets[idx].generation == 1 {
                idx = (idx + 1) & mask;
            }
            self.buckets[idx] = BucketEntry {
                generation: 1,
                slot: entry.slot,
                key: entry.key,
            };
        }
    }
}

#[inline]
fn hash_cell((x, y): (i64, i64)) -> usize {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h as usize
}

pub(super) fn find(
    lines: &[OwnedLine],
    scale: CoordinateScale,
    grid: &mut GridScratch,
) -> Option<(usize, usize)> {
    if lines.len() < 2 {
        return None;
    }
    grid.reset(lines.len());
    let cell_size = (1.0 / scale.factor()) as i64;
    let mut cells = std::mem::take(&mut grid.cells);
    for (index, line) in lines.iter().enumerate() {
        rasterize(line.line, cell_size, &mut cells);
        for &cell in &cells {
            let candidates = grid.cell_mut(cell);
            if let Some(candidate) = candidates.iter().copied().find(|&candidate| {
                let other = &lines[candidate];
                line.owner != other.owner && intersects(line, other, scale)
            }) {
                grid.cells = cells;
                return Some((line.owner, lines[candidate].owner));
            }
            candidates.push(index);
        }
    }
    grid.cells = cells;
    None
}

#[inline]
fn intersects(first: &OwnedLine, second: &OwnedLine, scale: CoordinateScale) -> bool {
    // Both X-projected overlap and segment intersection require overlapping X spans.
    if first.min_x > second.max_x || first.max_x < second.min_x {
        return false;
    }
    if overlap(first.line, second.line, scale) > 0.01 / scale.factor() {
        return true;
    }
    // Segment intersection additionally requires overlapping Y spans.
    if first.min_y > second.max_y || first.max_y < second.min_y {
        return false;
    }
    let Some(point) = first.line.intersection(second.line) else {
        return false;
    };
    let distance = [first.line.a, first.line.b, second.line.a, second.line.b]
        .into_iter()
        .map(|end| {
            let x = scale.unscale(end.x() - point.x());
            let y = scale.unscale(end.y() - point.y());
            (x * x + y * y).sqrt()
        })
        .fold(f64::MAX, f64::min);
    distance
        > if first.support && second.support {
            100.0
        } else {
            0.01
        }
}

fn overlap(first: Line, second: Line, scale: CoordinateScale) -> f64 {
    if !parallel(first, second) {
        return 0.0;
    }
    let between = Line::new(first.a, second.a);
    if between.length() > 1e-4 / scale.factor() && !parallel(first, between) {
        return 0.0;
    }
    let (a_min, a_max) = (first.a.x().min(first.b.x()), first.a.x().max(first.b.x()));
    let (b_min, b_max) = (
        second.a.x().min(second.b.x()),
        second.a.x().max(second.b.x()),
    );
    if a_min > b_max || a_max < b_min {
        return 0.0;
    }
    // Preserve the source's X projection, including NaN for vertical overlap.
    (a_max.min(b_max) - a_min.max(b_min)).max(0) as f64 / ((a_max - a_min) as f64 / first.length())
}
fn parallel(first: Line, second: Line) -> bool {
    let a = [
        (first.b.x() - first.a.x()) as f64,
        (first.b.y() - first.a.y()) as f64,
    ];
    let b = [
        (second.b.x() - second.a.x()) as f64,
        (second.b.y() - second.a.y()) as f64,
    ];
    let cross = a[0] * b[1] - a[1] * b[0];
    cross * cross < (1e-4_f64 * 1e-4) * (a[0] * a[0] + a[1] * a[1]) * (b[0] * b[0] + b[1] * b[1])
}

fn rasterize(line: Line, cell: i64, output: &mut Vec<(i64, i64)>) {
    output.clear();
    let start = [line.a.x(), line.a.y()];
    let end = [line.b.x(), line.b.y()];
    let mut current = start.map(|v| v / cell);
    let last = end.map(|v| v / cell);
    let ray = [end[0] - start[0], end[1] - start[1]];
    let step = ray.map(|v| if v >= 0 { 1 } else { -1 });
    let mut time = [f64::MAX; 2];
    let mut delta = [f64::MAX; 2];
    for axis in 0..2 {
        if ray[axis] != 0 {
            let boundary = (current[axis] + step[axis] + i64::from(step[axis] < 0)) * cell;
            time[axis] = (boundary - start[axis]) as f64 / ray[axis] as f64;
            delta[axis] = cell as f64 / ray[axis] as f64 * step[axis] as f64;
        }
    }
    output.push((current[0], current[1]));
    while current != last {
        let axis = if current[0] == last[0] {
            1
        } else if current[1] == last[1] || time[0] < time[1] {
            0
        } else {
            1
        };
        current[axis] += step[axis];
        time[axis] += delta[axis];
        output.push((current[0], current[1]));
    }
}
