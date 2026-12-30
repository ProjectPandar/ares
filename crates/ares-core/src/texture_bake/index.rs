//! `TextureBakeIndex.cpp`: position welding on quantised grids (`TextureBakeIndex.hpp:19-154`).

use std::collections::HashMap;

use super::math::Vec3f;

pub const WELD_GRID_EXPORT: f64 = 1e4;
pub const WELD_GRID_GEOMETRY: f64 = 1e5;
pub const WELD_GRID_DECIMATION: f64 = 1e6;

#[inline]
fn grid_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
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
    let mut map: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut vertex_id = Vec::with_capacity(positions.len());
    let mut next_id = 0i32;
    for p in positions {
        let key = (
            grid_round(f64::from(p[0]) * quant),
            grid_round(f64::from(p[1]) * quant),
            grid_round(f64::from(p[2]) * quant),
        );
        let id = *map.entry(key).or_insert_with(|| {
            let id = next_id;
            next_id += 1;
            id
        });
        vertex_id.push(id);
    }
    WeldResult {
        vertex_id,
        unique_count: next_id,
    }
}
