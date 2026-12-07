//! The round profile of `TriangleMesh.cpp::its_make_snap`.

use super::CutMesh;
use std::f32::consts::FRAC_PI_2;

const SECTORS: u32 = 10;
const TIP_RADIUS: f32 = 0.5;

pub(super) fn snap_mesh([space, bulge]: [f32; 2]) -> CutMesh {
    let mut mesh = CutMesh::default();
    append_jaw(&mut mesh, -space, FRAC_PI_2, space, bulge);
    append_jaw(&mut mesh, space, 3.0 * FRAC_PI_2, space, bulge);
    mesh
}

fn append_jaw(mesh: &mut CutMesh, center_x: f32, rotation: f32, space: f32, bulge: f32) {
    let base = mesh.vertices.len() as u32;
    let tip = base + 1;
    mesh.vertices
        .extend([[center_x, 0.0, 0.0], [center_x, 0.0, 1.0]]);

    let base_arc = space.acos();
    let tip_arc = (space / TIP_RADIUS).acos();
    let base_step = base_arc / SECTORS as f32;
    let tip_step = tip_arc / SECTORS as f32;
    let mut base_angle = rotation - base_arc;
    let mut tip_angle = rotation - tip_arc;
    let bulge_radius = 1.0 + bulge;
    let flattening = (1.0 - bulge_radius) / bulge_radius;
    let bulge_factor = 1.0 - flattening;
    let squared_bulge_factor = bulge_factor * bulge_factor;

    for sector in 0..=2 * SECTORS {
        let (sin, cos) = crate::scalar_math::sincosf::sin_cos(base_angle);
        let (tip_sin, tip_cos) = crate::scalar_math::sincosf::sin_cos(tip_angle);
        let bulge = (1.0 / (1.0 + (1.0 / squared_bulge_factor - 1.0) * (sin * sin))).sqrt();
        mesh.vertices.extend([
            [-sin, cos, 0.0],
            [-sin * bulge, cos * bulge, 0.5],
            [-tip_sin * TIP_RADIUS, tip_cos * TIP_RADIUS, 1.0],
        ]);
        let last = base + 4 + 3 * sector;
        if sector == 0 {
            mesh.triangles.extend([
                [base, last - 2, last - 1],
                [base, last - 1, last],
                [base, last, tip],
            ]);
        } else {
            mesh.triangles.extend([
                [base, last - 2, last - 5],
                [last - 2, last - 1, last - 5],
                [last - 1, last - 4, last - 5],
                [last - 4, last - 1, last],
                [last, last - 3, last - 4],
                [last, tip, last - 3],
            ]);
        }
        base_angle += base_step;
        tip_angle += tip_step;
    }

    let last = base + 4 + 6 * SECTORS;
    mesh.triangles.extend([
        [base, tip, last],
        [base, last, last - 1],
        [base, last - 1, last - 2],
    ]);
}
