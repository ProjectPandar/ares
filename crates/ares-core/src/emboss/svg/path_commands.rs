//! nanosvg path command state updates (`nanosvg.h:1958-2261`).

use super::path::PathBuilder;
use super::transform::Transform;
use std::f32::consts::PI;

pub(super) fn path_move_to(
    state: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    if rel {
        state.0 += args[0];
        state.1 += args[1];
    } else {
        state.0 = args[0];
        state.1 = args[1];
    }
    builder.move_to(state.0, state.1);
}

pub(super) fn path_line_to(
    state: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    if rel {
        state.0 += args[0];
        state.1 += args[1];
    } else {
        state.0 = args[0];
        state.1 = args[1];
    }
    builder.line_to(state.0, state.1);
}

pub(super) fn path_hv_to(
    state: &mut (f32, f32),
    builder: &mut PathBuilder,
    arg: f32,
    rel: bool,
    horizontal: bool,
) {
    if horizontal {
        if rel {
            state.0 += arg;
        } else {
            state.0 = arg;
        }
    } else if rel {
        state.1 += arg;
    } else {
        state.1 = arg;
    }
    builder.line_to(state.0, state.1);
}

pub(super) fn path_cubic_to(
    state: &mut (f32, f32),
    second: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    let (x1, y1) = *state;
    let (cx1, cy1, cx2, cy2, x2, y2) = if rel {
        (
            x1 + args[0],
            y1 + args[1],
            x1 + args[2],
            y1 + args[3],
            x1 + args[4],
            y1 + args[5],
        )
    } else {
        (args[0], args[1], args[2], args[3], args[4], args[5])
    };
    builder.cubic_to([cx1, cy1], [cx2, cy2], [x2, y2]);
    *second = (cx2, cy2);
    *state = (x2, y2);
}

pub(super) fn path_cubic_short(
    state: &mut (f32, f32),
    second: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    let (x1, y1) = *state;
    let (cx2, cy2, x2, y2) = if rel {
        (x1 + args[0], y1 + args[1], x1 + args[2], y1 + args[3])
    } else {
        (args[0], args[1], args[2], args[3])
    };
    let (cx1, cy1) = (2.0 * x1 - second.0, 2.0 * y1 - second.1);
    builder.cubic_to([cx1, cy1], [cx2, cy2], [x2, y2]);
    *second = (cx2, cy2);
    *state = (x2, y2);
}

pub(super) fn path_quad_to(
    state: &mut (f32, f32),
    second: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    let (x1, y1) = *state;
    let (cx, cy, x2, y2) = if rel {
        (x1 + args[0], y1 + args[1], x1 + args[2], y1 + args[3])
    } else {
        (args[0], args[1], args[2], args[3])
    };
    let cx1 = x1 + 2.0 / 3.0 * (cx - x1);
    let cy1 = y1 + 2.0 / 3.0 * (cy - y1);
    let cx2 = x2 + 2.0 / 3.0 * (cx - x2);
    let cy2 = y2 + 2.0 / 3.0 * (cy - y2);
    builder.cubic_to([cx1, cy1], [cx2, cy2], [x2, y2]);
    *second = (cx, cy);
    *state = (x2, y2);
}

pub(super) fn path_quad_short(
    state: &mut (f32, f32),
    second: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    let (x1, y1) = *state;
    let (x2, y2) = if rel {
        (x1 + args[0], y1 + args[1])
    } else {
        (args[0], args[1])
    };
    let (cx, cy) = (2.0 * x1 - second.0, 2.0 * y1 - second.1);
    let cx1 = x1 + 2.0 / 3.0 * (cx - x1);
    let cy1 = y1 + 2.0 / 3.0 * (cy - y1);
    let cx2 = x2 + 2.0 / 3.0 * (cx - x2);
    let cy2 = y2 + 2.0 / 3.0 * (cy - y2);
    builder.cubic_to([cx1, cy1], [cx2, cy2], [x2, y2]);
    *second = (cx, cy);
    *state = (x2, y2);
}

fn vec_angle(ux: f32, uy: f32, vx: f32, vy: f32) -> f32 {
    let dot = ux * vx + uy * vy;
    let magnitude = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
    let r = (dot / magnitude).clamp(-1.0, 1.0);
    (if ux * vy < uy * vx { -1.0 } else { 1.0 }) * r.acos()
}

pub(super) fn path_arc_to(
    state: &mut (f32, f32),
    builder: &mut PathBuilder,
    args: &[f32],
    rel: bool,
) {
    let mut rx = args[0].abs();
    let mut ry = args[1].abs();
    let rotx = args[2] / 180.0 * PI;
    let fa = if args[3].abs() > 1e-6 { 1 } else { 0 };
    let fs = if args[4].abs() > 1e-6 { 1 } else { 0 };
    let (x1, y1) = *state;
    let (x2, y2) = if rel {
        (x1 + args[5], y1 + args[6])
    } else {
        (args[5], args[6])
    };
    let (dx, dy) = (x1 - x2, y1 - y2);
    let d = (dx * dx + dy * dy).sqrt();
    if d < 1e-6 || rx < 1e-6 || ry < 1e-6 {
        builder.line_to(x2, y2);
        *state = (x2, y2);
        return;
    }
    let (sinrx, cosrx) = rotx.sin_cos();
    let x1p = cosrx * dx / 2.0 + sinrx * dy / 2.0;
    let y1p = -sinrx * dx / 2.0 + cosrx * dy / 2.0;
    let mut d = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if d > 1.0 {
        d = d.sqrt();
        rx *= d;
        ry *= d;
    }
    let mut s = 0.0;
    let sa = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let sb = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let sa = sa.max(0.0);
    if sb > 0.0 {
        s = (sa / sb).sqrt();
    }
    if fa == fs {
        s = -s;
    }
    let cxp = s * rx * y1p / ry;
    let cyp = s * -ry * x1p / rx;
    let cx = (x1 + x2) / 2.0 + cosrx * cxp - sinrx * cyp;
    let cy = (y1 + y2) / 2.0 + sinrx * cxp + cosrx * cyp;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let a1 = vec_angle(1.0, 0.0, ux, uy);
    let mut da = vec_angle(ux, uy, vx, vy);
    if fs == 0 && da > 0.0 {
        da -= 2.0 * PI;
    } else if fs == 1 && da < 0.0 {
        da += 2.0 * PI;
    }
    let t = Transform([cosrx, sinrx, -sinrx, cosrx, cx, cy]);
    let ndivs = (da.abs() / (PI * 0.5) + 1.0) as i32;
    let mut hda = (da / ndivs as f32) / 2.0;
    if hda.abs() < 1e-3 {
        hda *= 0.5;
    } else {
        hda = (1.0 - hda.cos()) / hda.sin();
    }
    let mut kappa = (4.0 / 3.0 * hda).abs();
    if da < 0.0 {
        kappa = -kappa;
    }
    let (mut px, mut py, mut ptanx, mut ptany) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..=ndivs {
        let a = a1 + da * (i as f32 / ndivs as f32);
        let (sin, cos) = a.sin_cos();
        let (x, y) = t.point(cos * rx, sin * ry);
        let (tanx, tany) = t.vec(-sin * rx * kappa, cos * ry * kappa);
        if i > 0 {
            builder.cubic_to([px + ptanx, py + ptany], [x - tanx, y - tany], [x, y]);
        }
        px = x;
        py = y;
        ptanx = tanx;
        ptany = tany;
    }
    *state = (x2, y2);
}
