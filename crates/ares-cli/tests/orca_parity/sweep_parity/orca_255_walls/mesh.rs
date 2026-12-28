use std::collections::HashMap;

pub(crate) fn ear_clip(polygon: &[(f32, f32)]) -> Vec<[usize; 3]> {
    fn cross(o: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    }
    let mut ring: Vec<usize> = (0..polygon.len()).collect();
    if ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(&a, &b)| polygon[a].0 * polygon[b].1 - polygon[b].0 * polygon[a].1)
        .sum::<f32>()
        < 0.0
    {
        ring.reverse();
    }
    let mut triangles = Vec::new();
    while ring.len() > 3 {
        let mut clipped = false;
        for i in 0..ring.len() {
            let (a, b, c) = (
                polygon[ring[i]],
                polygon[ring[(i + 1) % ring.len()]],
                polygon[ring[(i + 2) % ring.len()]],
            );
            if cross(a, b, c) <= 0.0 {
                continue;
            }
            let inside = ring.iter().enumerate().any(|(j, &p)| {
                j != i
                    && j != (i + 1) % ring.len()
                    && j != (i + 2) % ring.len()
                    && cross(a, b, polygon[p]) > 0.0
                    && cross(b, c, polygon[p]) > 0.0
                    && cross(c, a, polygon[p]) > 0.0
            });
            if !inside {
                triangles.push([
                    ring[i],
                    ring[(i + 1) % ring.len()],
                    ring[(i + 2) % ring.len()],
                ]);
                ring.remove((i + 1) % ring.len());
                clipped = true;
                break;
            }
        }
        assert!(clipped, "ear clipping made no progress");
    }
    triangles.push([ring[0], ring[1], ring[2]]);
    triangles
}

pub(crate) fn prism(
    polygon: &[(f32, f32)],
    (z0, z1): (f32, f32),
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let ccw: Vec<(f32, f32)> = {
        let area: f32 = polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|(&a, &b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        if area < 0.0 {
            polygon.iter().rev().copied().collect()
        } else {
            polygon.to_vec()
        }
    };
    let polygon = ccw.as_slice();
    let n = polygon.len();
    let mut vertices = Vec::new();
    for z in [z0, z1] {
        vertices.extend(polygon.iter().map(|&(x, y)| [x, y, z]));
    }
    let mut triangles = Vec::new();
    for [a, b, c] in ear_clip(polygon) {
        triangles.push([a, c, b]);
        triangles.push([n + a, n + b, n + c]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        triangles.push([i, j, j + n]);
        triangles.push([i, j + n, i + n]);
    }
    (vertices, triangles)
}

pub(crate) fn append_mesh(
    target: &mut (Vec<[f32; 3]>, Vec<[usize; 3]>),
    source: (Vec<[f32; 3]>, Vec<[usize; 3]>),
) {
    let offset = target.0.len();
    target.0.extend(source.0);
    target.1.extend(
        source
            .1
            .into_iter()
            .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "the witness box takes its three extents directly"
)]
pub(crate) fn box_mesh(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z0: f32,
    z1: f32,
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    prism(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], (z0, z1))
}

pub(crate) fn grid_prism(
    xs: &[f32],
    ys: &[f32],
    inside: impl Fn(f32, f32) -> bool,
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let z0 = 0.0_f32;
    let z1 = 1.0_f32;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut ids: HashMap<(usize, usize, u8), usize> = HashMap::new();
    let mut vert = |ix: usize, iy: usize, top: bool, vertices: &mut Vec<[f32; 3]>| -> usize {
        *ids.entry((ix, iy, u8::from(top))).or_insert_with(|| {
            vertices.push([xs[ix], ys[iy], if top { z1 } else { z0 }]);
            vertices.len() - 1
        })
    };
    let active =
        |ix: usize, iy: usize| inside((xs[ix] + xs[ix + 1]) * 0.5, (ys[iy] + ys[iy + 1]) * 0.5);
    for iy in 0..ys.len() - 1 {
        for ix in 0..xs.len() - 1 {
            if !active(ix, iy) {
                continue;
            }
            let b00 = vert(ix, iy, false, &mut vertices);
            let b10 = vert(ix + 1, iy, false, &mut vertices);
            let b11 = vert(ix + 1, iy + 1, false, &mut vertices);
            let b01 = vert(ix, iy + 1, false, &mut vertices);
            let t00 = vert(ix, iy, true, &mut vertices);
            let t10 = vert(ix + 1, iy, true, &mut vertices);
            let t11 = vert(ix + 1, iy + 1, true, &mut vertices);
            let t01 = vert(ix, iy + 1, true, &mut vertices);
            triangles.extend([[t00, t10, t11], [t00, t11, t01]]);
            triangles.extend([[b00, b11, b10], [b00, b01, b11]]);
            if iy == 0 || !active(ix, iy - 1) {
                triangles.extend([[b00, b10, t10], [b00, t10, t00]]);
            }
            if iy + 1 == ys.len() - 1 || !active(ix, iy + 1) {
                triangles.extend([[b11, b01, t01], [b11, t01, t11]]);
            }
            if ix == 0 || !active(ix - 1, iy) {
                triangles.extend([[b01, b00, t00], [b01, t00, t01]]);
            }
            if ix + 1 == xs.len() - 1 || !active(ix + 1, iy) {
                triangles.extend([[b10, b11, t11], [b10, t11, t10]]);
            }
        }
    }
    (vertices, triangles)
}

#[expect(
    clippy::excessive_precision,
    reason = "keeps the upstream witness coordinates exact"
)]
pub(crate) const NOTCHED_STRIP: &[(f32, f32)] = &[
    (7.087503, -23.391709),
    (7.087132, -20.561941),
    (7.086747, -20.553248),
    (7.073628, -20.405423),
    (7.073626, -20.392159),
    (7.086708, -20.244320),
    (7.087091, -20.235627),
    (7.086662, -16.961945),
    (7.086277, -16.953252),
    (7.073158, -16.805426),
    (7.073156, -16.792162),
    (7.086238, -16.644323),
    (7.086621, -16.635629),
    (7.086192, -13.361943),
    (7.085807, -13.353250),
    (7.072688, -13.205426),
    (7.072686, -13.192162),
    (7.085768, -13.044324),
    (7.086151, -13.035631),
    (7.085722, -9.761944),
    (7.085337, -9.753253),
    (7.072218, -9.605425),
    (7.072216, -9.592161),
    (7.085298, -9.444322),
    (7.085681, -9.435629),
    (7.085253, -6.161945),
    (7.084868, -6.153252),
    (7.071749, -6.005424),
    (7.071747, -5.992161),
    (7.084828, -5.844323),
    (7.085211, -5.835630),
    (7.084783, -2.561944),
    (7.084398, -2.553251),
    (7.071279, -2.405423),
    (7.071277, -2.392160),
    (7.084358, -2.244322),
    (7.084741, -2.235629),
    (7.084313, 1.038057),
    (7.083928, 1.046751),
    (7.070809, 1.194575),
    (7.070807, 1.207839),
    (7.083888, 1.355677),
    (7.084271, 1.364370),
    (7.083843, 4.638057),
    (7.083458, 4.646751),
    (7.070339, 4.794575),
    (7.070337, 4.807839),
    (7.083418, 4.955677),
    (7.083801, 4.964370),
    (7.083372, 8.238057),
    (7.082987, 8.246750),
    (7.069868, 8.394573),
    (7.069866, 8.407837),
    (7.082948, 8.555676),
    (7.083331, 8.564369),
    (7.082902, 11.838056),
    (7.082517, 11.846749),
    (7.069398, 11.994573),
    (7.069396, 12.007837),
    (7.082478, 12.155676),
    (7.082861, 12.164370),
    (7.082432, 15.438057),
    (7.082047, 15.446750),
    (7.068928, 15.594573),
    (7.068926, 15.607837),
    (7.082008, 15.755676),
    (7.082391, 15.764369),
    (7.081962, 19.038059),
    (7.081577, 19.046752),
    (7.068458, 19.194574),
    (7.068456, 19.207839),
    (7.081538, 19.355678),
    (7.081921, 19.364372),
    (7.081495, 22.594134),
    (6.593891, 22.594071),
    (6.594318, 19.358230),
    (6.581172, 19.201141),
    (6.594355, 19.044073),
    (6.594788, 15.758227),
    (6.581642, 15.601139),
    (6.594825, 15.444071),
    (6.595258, 12.158228),
    (6.582111, 12.001139),
    (6.595295, 11.844070),
    (6.595728, 8.558227),
    (6.582582, 8.401139),
    (6.595765, 8.244072),
    (6.596197, 4.958229),
    (6.583052, 4.801135),
    (6.596236, 4.644072),
    (6.596667, 1.358228),
    (6.583522, 1.201135),
    (6.597106, 1.044072),
    (6.597137, -2.241771),
    (6.583992, -2.398865),
    (6.597176, -2.555929),
    (6.597607, -5.841771),
    (6.584462, -5.998865),
    (6.597646, -6.155929),
    (6.598078, -9.441771),
    (6.584931, -9.598860),
    (6.598115, -9.755930),
    (6.598548, -13.041773),
    (6.585402, -13.198861),
    (6.598585, -13.355929),
    (6.599018, -16.641771),
    (6.585871, -16.798860),
    (6.599055, -16.955931),
    (6.599488, -20.241769),
    (6.586342, -20.398858),
    (6.599525, -20.555927),
    (6.599898, -23.391773),
];
