//! Support fill patterns and the tree wall limit from
//! `OrcaSlicer/src/libslic3r/Support/SupportParameters.hpp`.

use std::f64::consts::PI;

/// `tree_branch_diameter_double_wall_area_scaled`
/// (`SupportParameters.hpp:186-188`): branches larger than this area get a
/// second wall; lattice units².
pub(crate) fn tree_double_wall_area(tree_support_wall_count: i32, units_per_mm: f64) -> f64 {
    match tree_support_wall_count {
        count if count > 1 => 0.1,
        0 => 0.25 * (5.0 * units_per_mm).powi(2) * PI,
        _ => f64::MAX,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RaftFillPattern {
    Rectilinear,
    SupportBase,
    Honeycomb,
    Concentric,
    SpiralInset,
    Grid,
}
