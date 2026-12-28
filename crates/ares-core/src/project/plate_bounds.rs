//! Printable plate bounds shared by the plater and saved project export.

use crate::ProjectSettings;

pub(crate) type Shape = ([f64; 2], [f64; 2]);
pub(crate) type BoundingBox = ([f64; 3], [f64; 3]);

/// `BuildVolume::SceneEpsilon` (`BuildVolume.hpp:110`, `libslic3r.h:57`).
pub(crate) const SCENE_EPSILON: f64 = 1e-4;

pub(crate) fn shape(settings: &ProjectSettings) -> Shape {
    let Some(first) = settings.printer.remaining.printable_area.0.first() else {
        // `get_extents` on an empty point set keeps `BoundingBoxBase`'s default
        // undefined box at min == max == 0 (`BoundingBox.hpp:24,98-112`).
        return ([0.0; 2], [0.0; 2]);
    };
    let (mut min, mut max) = ([first.x, first.y], [first.x, first.y]);
    for point in &settings.printer.remaining.printable_area.0[1..] {
        min = [min[0].min(point.x), min[1].min(point.y)];
        max = [max[0].max(point.x), max[1].max(point.y)];
    }
    (min, max)
}

/// Integer dimensions set the grid spacing (`OrcaSlicer.cpp:4371-4374`).
pub(crate) fn dimensions((min, max): Shape) -> (i32, i32) {
    ((max[0] - min[0]) as i32, (max[1] - min[1]) as i32)
}

/// `PartPlate::get_build_volume(false)` (`PartPlate.cpp:5255-5273`) uses the
/// translated printable shape, including its offset from the grid origin.
pub(crate) fn build_volume((min, max): Shape, origin: [f64; 2], height: i32) -> BoundingBox {
    (
        [
            min[0] + origin[0] - SCENE_EPSILON,
            min[1] + origin[1] - SCENE_EPSILON,
            -SCENE_EPSILON,
        ],
        [
            max[0] + origin[0] + SCENE_EPSILON,
            max[1] + origin[1] + SCENE_EPSILON,
            f64::from(height) + SCENE_EPSILON,
        ],
    )
}

/// Touching an expanded face alone does not count (`BoundingBox.hpp:170-173`).
pub(crate) fn intersects((min, max): BoundingBox, bbox: &BoundingBox) -> bool {
    (0..3).all(|axis| min[axis] < bbox.1[axis] && max[axis] > bbox.0[axis])
}

/// `compute_colum_count` (`PartPlate.hpp:38-48`), ported verbatim: the
/// float `sqrt`/`round` comparison decides the column count, not an f64
/// `ceil`, so boundary counts match upstream exactly.
pub(crate) fn compute_colum_count(count: usize) -> usize {
    let value = (count as f32).sqrt();
    let round_value = value.round();
    if value > round_value {
        (round_value + 1.0) as usize
    } else {
        round_value as usize
    }
}

pub(crate) fn plate_dimensions(settings: &ProjectSettings) -> (i32, i32) {
    dimensions(shape(settings))
}

/// `PartPlateList::compute_origin` / `compute_shape_position`
/// (`PartPlate.cpp:3915-3962`) with the 1/5 gap of `plate_stride_x/y`
/// (`:4836-4849`).
pub(crate) fn plate_origin_at(index: usize, cols: usize, (width, depth): (i32, i32)) -> (f64, f64) {
    let row = index / cols;
    let col = index % cols;
    let gap = 1.0 + 1.0 / 5.0;
    (
        col as f64 * (f64::from(width) * gap),
        -(row as f64) * (f64::from(depth) * gap),
    )
}

#[cfg(test)]
mod tests {
    use super::plate_origin_at;

    #[test]
    fn plate_origin_multiplies_the_gap_inside_the_width_product() {
        let gap = 1.0 + 1.0 / 5.0;
        let expected: f64 = 3.0 * (302.0 * gap);
        let (x, y) = plate_origin_at(15, 4, (302, 302));
        assert_eq!(x.to_bits(), expected.to_bits());
        assert_eq!(y.to_bits(), (-expected).to_bits());
    }
}
