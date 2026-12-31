//! `TextureBakeIndex.cpp`: position welding on quantised grids (`TextureBakeIndex.hpp:19-154`).

use super::math::Vec3f;

pub const WELD_GRID_EXPORT: f64 = 1e4;
pub const WELD_GRID_GEOMETRY: f64 = 1e5;
pub const WELD_GRID_DECIMATION: f64 = 1e6;

#[inline]
pub(super) fn grid_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

#[derive(Clone, Copy, Debug)]
struct Cell {
    qx: i64,
    qy: i64,
    qz: i64,
    val: i32,
}

impl Cell {
    const EMPTY: Self = Self {
        qx: 0,
        qy: 0,
        qz: 0,
        val: -1,
    };
}

/// `QuantizedPointMap` (`TextureBakeIndex.hpp:33-154`): open addressing with linear probing,
/// exact integer key comparison and -1 as the empty sentinel.
#[derive(Clone, Debug)]
pub(super) struct QuantizedPointMap {
    quant: f64,
    cells: Vec<Cell>,
    mask: usize,
    size: usize,
}

impl Default for QuantizedPointMap {
    fn default() -> Self {
        Self::new(1.0, 256)
    }
}

impl QuantizedPointMap {
    pub(super) fn new(quant: f64, expected: usize) -> Self {
        let mut cap = 16usize;
        let target = 16usize.max((expected as f64 / 0.6).ceil() as usize);
        while cap < target {
            cap *= 2;
        }
        let mut map = Self {
            quant,
            cells: Vec::new(),
            mask: 0,
            size: 0,
        };
        map.alloc(cap);
        map
    }

    pub(super) fn size(&self) -> usize {
        self.size
    }

    pub(super) fn get_or_insert(&mut self, p: Vec3f, value: i32) -> (i32, bool) {
        let quant = self.quant;
        self.get_or_insert_key(
            grid_round(f64::from(p[0]) * quant),
            grid_round(f64::from(p[1]) * quant),
            grid_round(f64::from(p[2]) * quant),
            value,
        )
    }

    pub(super) fn get_key(&self, a: i64, b: i64, c: i64) -> i32 {
        self.cells[self.slot(a, b, c)].val
    }

    pub(super) fn get_or_insert_key(
        &mut self,
        a: i64,
        b: i64,
        c: i64,
        value: i32,
    ) -> (i32, bool) {
        let index = self.slot(a, b, c);
        let cell = &mut self.cells[index];
        if cell.val != -1 {
            return (cell.val, false);
        }
        cell.qx = a;
        cell.qy = b;
        cell.qz = c;
        cell.val = value;
        self.size += 1;
        if self.size > (self.cells.len() as f64 * 0.7) as usize {
            self.grow();
        }
        (value, true)
    }

    fn alloc(&mut self, cap: usize) {
        self.cells.clear();
        self.cells.resize(cap, Cell::EMPTY);
        self.mask = cap - 1;
    }

    fn slot(&self, qx: i64, qy: i64, qz: i64) -> usize {
        let mut h = (qx as u32).wrapping_mul(0x9E37_79B1)
            ^ (qy as u32).wrapping_mul(0x85EB_CA77)
            ^ (qz as u32).wrapping_mul(0xC2B2_AE3D);
        h ^= h >> 15;
        let mut i = (h as usize) & self.mask;
        while self.cells[i].val != -1 {
            let cell = &self.cells[i];
            if cell.qx == qx && cell.qy == qy && cell.qz == qz {
                return i;
            }
            i = (i + 1) & self.mask;
        }
        i
    }

    fn grow(&mut self) {
        let old = std::mem::take(&mut self.cells);
        self.alloc(old.len() * 2);
        for cell in old {
            if cell.val != -1 {
                let index = self.slot(cell.qx, cell.qy, cell.qz);
                self.cells[index] = cell;
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriSoup {
    pub pos: Vec<Vec3f>,
    pub nrm: Vec<Vec3f>,
    pub exclude_weight: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeldResult {
    pub vertex_id: Vec<i32>,
    pub unique_count: i32,
}

/// `weld_vertices` (`TextureBakeIndex.cpp:11-27`): first occurrence of each quantised
/// position wins, in input order.
#[must_use]
pub fn weld_vertices(positions: &[Vec3f], quant: f64) -> WeldResult {
    let mut map = QuantizedPointMap::new(quant, positions.len().min(1 << 22));
    let mut vertex_id = Vec::with_capacity(positions.len());
    let mut next_id = 0i32;
    for &p in positions {
        let (id, inserted) = map.get_or_insert(p, next_id);
        if inserted {
            next_id += 1;
        }
        vertex_id.push(id);
    }
    WeldResult {
        vertex_id,
        unique_count: next_id,
    }
}
