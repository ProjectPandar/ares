// SPDX-License-Identifier: MPL-2.0
// Eigen algorithms copyright (C) Benoit Jacob and Gael Guennebaud.
// Mozilla Public License 2.0: https://mozilla.org/MPL/2.0/
// Geometry.cpp:432-454,471-479: proper-rotation extraction (mirror axis
// columns flipped to the maximum-trace candidate); Geometry.cpp:754-780 z-diff.
use crate::Transform3d;

pub(in crate::project_slice) fn rotation_diff_z(from: Transform3d, to: Transform3d) -> f64 {
    let from = crate::plater::transformation::rotation(from);
    let to = crate::plater::transformation::rotation(to);
    let axis = |angle: f64, index: usize| {
        let mut q = [0.0; 4];
        q[0] = (angle * 0.5).cos();
        q[index + 1] = (angle * 0.5).sin();
        q
    };
    let mut q = product(axis(to[2], 2), axis(to[1], 1));
    for next in [
        axis(to[0], 0),
        axis(-from[0], 0),
        axis(-from[1], 1),
        axis(-from[2], 2),
    ] {
        q = product(q, next);
    }
    let norm = (q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let angle = 2.0 * norm.atan2(q[0].abs());
    let axis_z = if q[0] < 0.0 { -q[3] } else { q[3] };
    if axis_z < 0.0 { -angle } else { angle }
}

fn product(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] + a[2] * b[0] + a[3] * b[1] - a[1] * b[3],
        a[0] * b[3] + a[3] * b[0] + a[1] * b[2] - a[2] * b[1],
    ]
}
