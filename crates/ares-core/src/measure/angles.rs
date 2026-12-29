use super::ops::{Hyperplane2, Hyperplane3, Line3, Quaternion, Vec2};
use super::types::{AngleAndEdges, EPSILON, Vec3};
use std::f64::consts::PI;

pub fn angle_edge_edge(e1: (Vec3, Vec3), e2: (Vec3, Vec3)) -> AngleAndEdges {
    if super::types::are_parallel_edges(e1, e2) {
        return AngleAndEdges::DUMMY;
    }
    let mut e1_unit = super::types::edge_direction(e1.0, e1.1);
    let mut e2_unit = super::types::edge_direction(e2.0, e2.1);
    let normal = e1_unit.cross(e2_unit).normalized();
    let plane = Hyperplane3::new(normal, e1.0);
    let mut e11_proj = plane.projection(e1.0);
    let mut e12_proj = plane.projection(e1.1);
    let mut e21_proj = plane.projection(e2.0);
    let mut e22_proj = plane.projection(e2.1);
    let coplanar = e2.0.minus(e21_proj).norm() < EPSILON && e2.1.minus(e22_proj).norm() < EPSILON;
    let qp = Quaternion::from_two_vectors(normal, Vec3::new(0.0, 0.0, 1.0));
    let qp_inverse = qp.inverse();
    let e11_rot = qp.rotate_vec(e11_proj);
    let e12_rot = qp.rotate_vec(e12_proj);
    let e21_rot = qp.rotate_vec(e21_proj);
    let e22_rot = qp.rotate_vec(e22_proj);
    let e11_rot_2d = Vec2::new(e11_rot.x(), e11_rot.y());
    let e12_rot_2d = Vec2::new(e12_rot.x(), e12_rot.y());
    let e21_rot_2d = Vec2::new(e21_rot.x(), e21_rot.y());
    let e22_rot_2d = Vec2::new(e22_rot.x(), e22_rot.y());
    let e1_rot_2d_line = Hyperplane2::through(e11_rot_2d, e12_rot_2d);
    let e2_rot_2d_line = Hyperplane2::through(e21_rot_2d, e22_rot_2d);
    let center_rot_2d = e1_rot_2d_line.intersection(&e2_rot_2d_line);
    let center = qp_inverse.rotate_vec(Vec3::new(
        center_rot_2d.0[0],
        center_rot_2d.0[1],
        e11_rot.z(),
    ));
    let mut out_e1 = e1;
    let mut out_e2 = e2;
    if center_rot_2d.minus(e11_rot_2d).squared_norm()
        > center_rot_2d.minus(e12_rot_2d).squared_norm()
    {
        std::mem::swap(&mut e11_proj, &mut e12_proj);
        std::mem::swap(&mut out_e1.0, &mut out_e1.1);
        e1_unit = e1_unit.scale(-1.0);
    }
    if center_rot_2d.minus(e21_rot_2d).squared_norm()
        > center_rot_2d.minus(e22_rot_2d).squared_norm()
    {
        std::mem::swap(&mut e21_proj, &mut e22_proj);
        std::mem::swap(&mut out_e2.0, &mut out_e2.1);
        e2_unit = e2_unit.scale(-1.0);
    }
    let angle = e1_unit.dot(e2_unit).clamp(-1.0, 1.0).acos();
    let e1_proj_mid = e11_proj.plus(e12_proj).scale(0.5);
    let e2_proj_mid = e21_proj.plus(e22_proj).scale(0.5);
    let radius = center
        .minus(e1_proj_mid)
        .norm()
        .min(center.minus(e2_proj_mid).norm());
    AngleAndEdges {
        angle,
        center,
        e1: out_e1,
        e2: out_e2,
        radius,
        coplanar,
    }
}

pub fn angle_edge_plane(e: (Vec3, Vec3), p: (i32, Vec3, Vec3)) -> AngleAndEdges {
    let (_idx, normal, origin) = p;
    let mut e1e2_unit = super::types::edge_direction(e.0, e.1);
    if super::types::are_perpendicular_vec(e1e2_unit, normal) {
        return AngleAndEdges::DUMMY;
    }
    let plane = Hyperplane3::new(normal, origin);
    let line = Line3::through(e.0, e.1);
    let inters = line.intersection_point(&plane);
    let mut e1 = e.0;
    let mut e2 = e.1;
    if e1.minus(inters).squared_norm() > e2.minus(inters).squared_norm() {
        std::mem::swap(&mut e1, &mut e2);
        e1e2_unit = e1e2_unit.scale(-1.0);
    }
    if super::types::are_parallel_vec(e1e2_unit, normal) {
        let basis = super::ops::orthonormal_basis(e1e2_unit);
        let radius = e1.plus(e2).scale(0.5).minus(inters).norm();
        let edge_on_plane_dir = if basis[1].dot(origin.minus(inters)) >= 0.0 {
            basis[1]
        } else {
            basis[1].scale(-1.0)
        };
        let mut edge_on_plane = (inters, inters.plus(edge_on_plane_dir.scale(radius)));
        if !inters.is_approx(e1) {
            edge_on_plane.0 = edge_on_plane.0.plus(edge_on_plane_dir.scale(radius));
            edge_on_plane.1 = edge_on_plane.1.plus(edge_on_plane_dir.scale(radius));
        }
        return AngleAndEdges {
            angle: 0.5 * PI,
            center: inters,
            e1: (e1, e2),
            e2: edge_on_plane,
            radius,
            coplanar: inters.is_approx(e1),
        };
    }
    let e1e2 = e2.minus(e1);
    let e1e2_len = e1e2.norm();
    let temp = normal.cross(e1e2);
    let edge_on_plane_unit = normal.cross(temp).normalized();
    let mut edge_on_plane = (origin, origin.plus(edge_on_plane_unit.scale(e1e2_len)));
    let test_edge = edge_on_plane.1.minus(edge_on_plane.0).cross(e1e2);
    if test_edge.dot(temp) < 0.0 {
        edge_on_plane = (origin, origin.minus(edge_on_plane_unit.scale(e1e2_len)));
    }
    let mut ret = angle_edge_edge((e1, e2), edge_on_plane);
    ret.radius = inters.minus(e1.plus(e2).scale(0.5)).norm();
    ret
}

fn solve_2x3_col_piv_qr(n1: Vec3, n2: Vec3, b1: f64, b2: f64) -> Vec3 {
    let mut qr = [[n1.x(), n1.y(), n1.z()], [n2.x(), n2.y(), n2.z()]];
    let col_norm = |j: usize| -> f64 { (qr[0][j] * qr[0][j] + qr[1][j] * qr[1][j]).sqrt() };
    let mut direct = [col_norm(0), col_norm(1), col_norm(2)];
    let mut updated = direct;
    let max_norm = updated.iter().cloned().fold(f64::MIN, f64::max);
    let threshold_helper = (max_norm * f64::EPSILON) * (max_norm * f64::EPSILON) / 2.0;
    let norm_downdate_threshold = f64::EPSILON.sqrt();
    let mut tau = [0.0_f64; 2];
    let mut perm = [0_usize, 1, 2];
    let mut nonzero_pivots = 2_usize;
    for k in 0..2 {
        let mut biggest = k;
        let mut biggest_val = updated[k];
        for (j, &value) in updated.iter().enumerate().skip(k + 1) {
            if value > biggest_val {
                biggest_val = value;
                biggest = j;
            }
        }
        let biggest_sq = biggest_val * biggest_val;
        if nonzero_pivots == 2 && biggest_sq < threshold_helper * ((2 - k) as f64) {
            nonzero_pivots = k;
        }
        if k != biggest {
            for row in qr.iter_mut() {
                row.swap(k, biggest);
            }
            updated.swap(k, biggest);
            direct.swap(k, biggest);
            perm.swap(k, biggest);
        }
        let tail_sq = if 2 - k == 1 { 0.0 } else { qr[1][k] * qr[1][k] };
        let c0 = qr[k][k];
        let tol = f64::MIN_POSITIVE;
        let (beta, essential) = if tail_sq <= tol {
            tau[k] = 0.0;
            (c0, 0.0)
        } else {
            let mut beta = (c0 * c0 + tail_sq).sqrt();
            if c0 >= 0.0 {
                beta = -beta;
            }
            let essential = qr[1][k] / (c0 - beta);
            tau[k] = (beta - c0) / beta;
            (beta, essential)
        };
        qr[1][k] = essential;
        qr[k][k] = beta;
        let [row0, row1] = &mut qr;
        for (j, top) in row0.iter_mut().enumerate().skip(k + 1) {
            if tau[k] != 0.0 {
                let tmp = essential * row1[j] + *top;
                *top -= tau[k] * tmp;
                row1[j] -= tau[k] * essential * tmp;
            }
        }
        for j in (k + 1)..3 {
            downgrade_column_norm(
                j,
                k,
                &qr,
                (&mut updated, &mut direct),
                norm_downdate_threshold,
            );
        }
    }
    let mut c = [b1, b2];
    for k in (0..nonzero_pivots).rev() {
        if tau[k] != 0.0 {
            let essential = qr[1][k];
            let tmp = essential * c[1] + c[0];
            c[0] -= tau[k] * tmp;
            c[1] -= tau[k] * essential * tmp;
        }
    }
    let r11 = qr[1][1];
    let c1 = c[1] / r11;
    let r01 = qr[0][1];
    let r00 = qr[0][0];
    let c0 = (c[0] - r01 * c1) / r00;
    let mut x = [0.0_f64; 3];
    if nonzero_pivots > 0 {
        x[perm[0]] = c0;
    }
    if nonzero_pivots > 1 {
        x[perm[1]] = c1;
    }
    Vec3(x)
}

pub fn angle_plane_plane(p1: (i32, Vec3, Vec3), p2: (i32, Vec3, Vec3)) -> AngleAndEdges {
    let (_idx1, normal1, origin1) = p1;
    let (_idx2, normal2, origin2) = p2;
    if super::types::are_parallel_vec(normal1, normal2) {
        return AngleAndEdges::DUMMY;
    }
    let b = [origin1.dot(normal1), origin2.dot(normal2)];
    let intersection_line_origin = solve_2x3_col_piv_qr(normal1, normal2, b[0], b[1]);
    let intersection_line_direction = normal1.cross(normal2).normalized();
    let intersection_line =
        Line3::from_origin_direction(intersection_line_origin, intersection_line_direction);
    let origin1_proj = intersection_line.projection(origin1);
    let origin2_proj = intersection_line.projection(origin2);
    let edge_on_plane1_unit = origin1.minus(origin1_proj).normalized();
    let edge_on_plane2_unit = origin2.minus(origin2_proj).normalized();
    let radius = 10.0_f64.max(
        origin1
            .minus(origin1_proj)
            .norm()
            .max(origin2.minus(origin2_proj).norm()),
    );
    let edge_on_plane1 = (
        origin1_proj.plus(edge_on_plane1_unit.scale(radius)),
        origin1_proj.plus(edge_on_plane1_unit.scale(2.0 * radius)),
    );
    let edge_on_plane2 = (
        origin2_proj.plus(edge_on_plane2_unit.scale(radius)),
        origin2_proj.plus(edge_on_plane2_unit.scale(2.0 * radius)),
    );
    let mut ret = angle_edge_edge(edge_on_plane1, edge_on_plane2);
    ret.radius = radius;
    ret
}

fn downgrade_column_norm(
    j: usize,
    k: usize,
    qr: &[[f64; 3]; 2],
    (updated, direct): (&mut [f64; 3], &mut [f64; 3]),
    norm_downdate_threshold: f64,
) {
    if updated[j] == 0.0 {
        return;
    }
    let mut temp = (qr[k][j].abs()) / updated[j];
    temp = (1.0 + temp) * (1.0 - temp);
    temp = temp.max(0.0);
    let ratio = updated[j] / direct[j];
    let temp2 = temp * (ratio * ratio);
    if temp2 <= norm_downdate_threshold {
        direct[j] = qr[1][j].abs();
        updated[j] = direct[j];
    } else {
        updated[j] *= temp.sqrt();
    }
}
