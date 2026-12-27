//! Printable-area bounding-box helpers used by the print-volume checks.

/// `BuildVolume.cpp:30-32`: printable-area xy extents.
pub(super) fn extents(area: &[crate::Point2d]) -> ([f64; 2], [f64; 2]) {
    let min = [
        area.iter().map(|p| p.x).fold(f64::INFINITY, f64::min),
        area.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
    ];
    let max = [
        area.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max),
        area.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
    ];
    (min, max)
}
