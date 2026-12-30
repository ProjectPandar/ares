//! `libslic3r/Tesselate.cpp:23–56/100–170/192–195` default GLU boundary.
mod kernel;

pub fn tessellate(contours: &[Vec<[f64; 3]>], z: f64, flip: bool) -> Vec<[f64; 3]> {
    kernel::tessellate(contours, z, flip)
}

pub(crate) fn triangulate_contours_2d(contours: &[Vec<[f64; 2]>]) -> Vec<[f64; 2]> {
    let contours_3d: Vec<Vec<[f64; 3]>> = contours
        .iter()
        .map(|ring| ring.iter().map(|&[u, v]| [u, v, 0.0]).collect())
        .collect();
    kernel::tessellate(&contours_3d, 0.0, false)
        .into_iter()
        .map(|[u, v, _]| [u, v])
        .collect()
}
