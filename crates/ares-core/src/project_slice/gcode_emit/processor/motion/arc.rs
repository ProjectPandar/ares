use super::super::motion_util::{
    argument_words, has_word, is_command, parse_numeric_word, strtod_word,
};
use super::word;
use crate::{geometry::arc_welder::arc_discretization_steps, options::GCodeFlavor};

/// `GCodeProcessor::process_G2_G3` fitting-word admission (`GCodeProcessor.cpp:6073-6125`):
/// an arc needs either a valid nonzero `R`, or `I`/`J` with every present word
/// carrying a value. Anything else returns before changing position, E or feedrate.
pub(in crate::project_slice::gcode_emit::processor) fn admits(code: &str) -> bool {
    let mut first: [Option<&str>; 3] = [None; 3];
    for token in argument_words(code) {
        let Some(&letter) = token.as_bytes().first() else {
            continue;
        };
        let slot = match letter {
            b'R' => 0,
            b'I' => 1,
            b'J' => 2,
            _ => continue,
        };
        if first[slot].is_none() {
            first[slot] = Some(token);
        }
    }
    if has_word(code, 'R') {
        return strtod_word(code, 'R').is_some_and(|value| (value as f32) != 0.0);
    }
    if first[1].is_none() && first[2].is_none() {
        return false;
    }
    first[1].is_none_or(|token| parse_numeric_word(&token[1..]).is_some())
        && first[2].is_none_or(|token| parse_numeric_word(&token[1..]).is_some())
}

pub(super) struct ArcMotion {
    pub(super) start: [f64; 3],
    pub(super) end: [f64; 3],
    pub(super) units: f32,
    /// Absolute E at the arc start (`m_start_position[E]`): the Marlin
    /// firmware branch accumulates `arc_target[E]` from this value in
    /// f32 (`GCodeProcessor.cpp:4741`), so the E deltas round at
    /// absolute magnitude like upstream.
    pub(super) start_e: f64,
    pub(super) e_delta: f64,
    pub(super) feedrate: f64,
    pub(super) gcode_flavor: GCodeFlavor,
}

/// The shared arc geometry (`process_G2_G3`, `GCodeProcessor.cpp:4548-
/// 4670`): the f32 center (`Vec3f rel_center`), the f64 start radius
/// (Eigen `.norm()` = the naive sqrt of the squared sum), and the signed
/// sweep — full circle (`|delta| < 1e-4`) pins 2*pi before the
/// clockwise adjustment. ONE derivation for the block generator, the id
/// counter, and the whole-arc first block.
pub(in crate::project_slice::gcode_emit::processor) struct ParsedArc {
    pub(in crate::project_slice::gcode_emit::processor) center: [f64; 2],
    pub(in crate::project_slice::gcode_emit::processor) start_radius: [f64; 2],
    /// The f32 (i, j) offsets — the Vec3f `rel_center` the MarlinFirmware
    /// segment math derives its radius from.
    pub(in crate::project_slice::gcode_emit::processor) rel_center: (f32, f32),
    pub(in crate::project_slice::gcode_emit::processor) radius: f64,
    pub(in crate::project_slice::gcode_emit::processor) sweep: f64,
}

/// `Geometry::ArcWelder::arc_center` (`ArcWelder.hpp:23-42`) in f32:
/// the center of an arc through `start`/`end` with signed radius `r`;
/// positive radius and CCW pick one side, the other combination the mirror.
/// Returns None when the endpoints coincide.
pub(in crate::project_slice::gcode_emit::processor) fn center_from_radius(
    start: [f64; 2],
    end: [f64; 2],
    radius: f32,
    ccw: bool,
) -> Option<[f32; 2]> {
    let start = [start[0] as f32, start[1] as f32];
    let end = [end[0] as f32, end[1] as f32];
    let v = [end[0] - start[0], end[1] - start[1]];
    let q2 = v[0] * v[0] + v[1] * v[1];
    if q2 <= 0.0 {
        return None;
    }
    let t2 = radius * radius / q2 - 0.25_f32;
    let t = if t2 > 0.0 { t2.sqrt() } else { 0.0 };
    let mid = [0.5_f32 * (start[0] + end[0]), 0.5_f32 * (start[1] + end[1])];
    let vp = [-v[1] * t, v[0] * t];
    Some(if (radius > 0.0) == ccw {
        [mid[0] + vp[0], mid[1] + vp[1]]
    } else {
        [mid[0] - vp[0], mid[1] - vp[1]]
    })
}

pub(in crate::project_slice::gcode_emit::processor) fn relative_center(
    code: &str,
    start: [f64; 2],
    end: [f64; 2],
    is_g2: bool,
    units: f32,
) -> Option<(f32, f32)> {
    let (mut i, mut j) = if let Some(r) = strtod_word(code, 'R').filter(|r| *r != 0.0) {
        let center = center_from_radius(start, end, r as f32, !is_g2)?;
        (
            (f64::from(center[0]) - start[0]) as f32,
            (f64::from(center[1]) - start[1]) as f32,
        )
    } else {
        (
            word(code, 'I').unwrap_or(0.0) as f32,
            word(code, 'J').unwrap_or(0.0) as f32,
        )
    };
    if units != 1.0 {
        i *= units;
        j *= units;
    }
    Some((i, j))
}

/// `GCodeProcessor.cpp:6191-6196`: signed sweep from the cross/dot angle.
pub(in crate::project_slice::gcode_emit::processor) fn sweep(
    start_radius: [f64; 2],
    end_radius: [f64; 2],
    is_g2: bool,
) -> f64 {
    let cross = start_radius[0] * end_radius[1] - start_radius[1] * end_radius[0];
    let dot = start_radius[0] * end_radius[0] + start_radius[1] * end_radius[1];
    let mut angle = cross.atan2(dot);
    if angle < 0.0 {
        angle += std::f64::consts::TAU;
    }
    if is_g2 {
        angle -= std::f64::consts::TAU;
    }
    angle
}

pub(in crate::project_slice::gcode_emit::processor) fn parse_arc(
    command: &str,
    code: &str,
    start: [f64; 3],
    end: [f64; 3],
    units: f32,
) -> Option<ParsedArc> {
    let is_g2 = is_command(command, "G2");
    let (i, j) = relative_center(code, [start[0], start[1]], [end[0], end[1]], is_g2, units)?;
    let center = [start[0] + f64::from(i), start[1] + f64::from(j)];
    let start_radius = [start[0] - center[0], start[1] - center[1]];
    let end_radius = [end[0] - center[0], end[1] - center[1]];
    // `Arc::start_radius()` is Eigen's `.norm()` = the naive sqrt of the
    // squared sum — not the compensated `hypot` — and the discretization
    // ceil sees the exact double it produces.
    let radius = (start_radius[0] * start_radius[0] + start_radius[1] * start_radius[1]).sqrt();
    if radius <= f64::EPSILON {
        return None;
    }
    let full_circle = (end[0] - start[0]).abs() < 1.0e-4 && (end[1] - start[1]).abs() < 1.0e-4;
    let sweep = if full_circle {
        std::f64::consts::TAU
    } else {
        sweep(start_radius, end_radius, is_g2)
    };
    Some(ParsedArc {
        center,
        start_radius,
        rel_center: (i, j),
        radius,
        sweep,
    })
}

/// Absolute `arc_target` XYZE of every discretized segment; the last one is
/// the commanded end (`GCodeProcessor.cpp:4741-4766,4809-4851`).
pub(super) fn targets(command: &str, code: &str, motion: ArcMotion) -> Option<Vec<[f64; 4]>> {
    let ArcMotion {
        start,
        end,
        start_e,
        e_delta,
        feedrate,
        gcode_flavor,
        units,
    } = motion;
    let parsed = parse_arc(command, code, start, end, units)?;
    let ParsedArc {
        center,
        start_radius,
        radius,
        sweep,
        rel_center: (i, j),
    } = parsed;
    let arc = ArcGeometry {
        start,
        end,
        start_e,
        center,
        start_radius,
        radius,
        e_delta,
        extrusion: e_delta as f32,
        feedrate,
        i,
        j,
        sweep,
    };
    Some(if gcode_flavor == GCodeFlavor::MarlinFirmware {
        marlin_targets(arc)
    } else {
        legacy_targets(arc)
    })
}

#[derive(Clone, Copy)]
struct ArcGeometry {
    start: [f64; 3],
    end: [f64; 3],
    start_e: f64,
    center: [f64; 2],
    start_radius: [f64; 2],
    /// Vec3d `start_radius()` norm — legacy branch only.
    radius: f64,
    e_delta: f64,
    extrusion: f32,
    feedrate: f64,
    i: f32,
    j: f32,
    sweep: f64,
}

fn marlin_targets(arc: ArcGeometry) -> Vec<[f64; 4]> {
    // `radius_mm = rel_center.norm()` (`GCodeProcessor.cpp:4723`): the
    // Marlin segment math runs on the Vec3f (f32) norm of the I/J
    // offsets — NOT the Vec3d `start_radius()` the legacy branch uses.
    // Keeping the two derivations separate preserves boundary-exact
    // segment counts (verified at the F458.1401 boundary where the
    // f64 radius flips the ceil by one).
    let radius_mm = (arc.i * arc.i + arc.j * arc.j).sqrt();
    let segment_mm = (8.0_f32 * radius_mm * 0.02)
        .sqrt()
        .min(arc.feedrate as f32 * (1.0 / 50.0))
        .clamp(0.1, 2.0);
    let flat_mm = (f64::from(radius_mm) * arc.sweep.abs()) as f32;
    let segments = ((flat_mm / segment_mm + 0.8) as usize).max(1);
    let inv_segments = 1.0_f32 / segments as f32;
    let theta = arc.sweep as f32 * inv_segments;
    let cos_theta = theta.cos();
    let sin_theta = theta.sin();
    let z_step = ((arc.end[2] - arc.start[2]) * f64::from(inv_segments)) as f32;
    // The stored float extrusion and inverse multiply in float
    // (`GCodeProcessor.cpp:6178-6181,6260`).
    let e_step = arc.extrusion * inv_segments;
    let mut rvec = [-arc.i, -arc.j];
    let mut correction = 25;
    // `AxisCoords` is `std::array<double, 4>` (`GCodeProcessor.hpp:392`):
    // `arc_target[X/Y] = center + rvec` stores the double sum directly,
    // and `arc_target[Z/E] += float step` accumulates into the double
    // slots from `m_start_position[Z/E]` (`GCodeProcessor.cpp:4741-4756`).
    // Targets stay double; only the rotation runs in f32 (`Vec2f rvec`).
    let mut z = arc.start[2];
    let mut e = arc.start_e;
    let mut targets = Vec::with_capacity(segments);

    for segment in 1..segments {
        correction -= 1;
        if correction == 0 {
            correction = 25;
            let angle = theta * segment as f32;
            let (sin, cos) = angle.sin_cos();
            rvec = [-arc.i * cos + arc.j * sin, -arc.i * sin - arc.j * cos];
        } else {
            let new_y = rvec[0] * sin_theta + rvec[1] * cos_theta;
            rvec[0] = rvec[0] * cos_theta - rvec[1] * sin_theta;
            rvec[1] = new_y;
        }
        z += f64::from(z_step);
        e += f64::from(e_step);
        targets.push([
            arc.center[0] + f64::from(rvec[0]),
            arc.center[1] + f64::from(rvec[1]),
            z,
            e,
        ]);
    }
    targets.push([
        arc.end[0],
        arc.end[1],
        arc.end[2],
        arc.start_e + arc.e_delta,
    ]);
    targets
}

fn legacy_targets(arc: ArcGeometry) -> Vec<[f64; 4]> {
    // `Arc::start_radius()` is Eigen's `.norm()` = the naive sqrt of the
    // squared sum — not the compensated `hypot` — and the discretization
    // ceil sees the exact double it produces (carried from the parse).
    let segments = arc_discretization_steps(arc.radius, arc.sweep.abs(), 0.0125);
    let inv_segments = 1.0 / segments as f64;
    let theta = arc.sweep * inv_segments;
    let z_step = (arc.end[2] - arc.start[2]) * inv_segments;
    // Promote the stored float extrusion before the double product
    // (`GCodeProcessor.cpp:6178-6181,6322`).
    let e_step = f64::from(arc.extrusion) * inv_segments;
    let squared_theta = theta * theta;
    let cos_theta = 1.0 - 0.5 * squared_theta;
    let sin_theta = theta - squared_theta * theta / 6.0;
    let mut radius_vector = arc.start_radius;
    let mut correction = 25;
    // `AxisCoords arc_target` is a double array (`GCodeProcessor.hpp:392`):
    // the double Taylor chain accumulates `arc_target[Z/E]` from
    // `m_start_position[Z/E]` with double steps, and only the rotation's
    // `r_axisi` takes the float round trip (`GCodeProcessor.cpp:4809-4841`).
    let mut z = arc.start[2];
    let mut e = arc.start_e;
    let mut targets = Vec::with_capacity(segments);

    for segment in 1..segments {
        if correction == 0 {
            let angle = segment as f64 * theta;
            let (sin, cos) = angle.sin_cos();
            radius_vector = [
                -f64::from(arc.i) * cos + f64::from(arc.j) * sin,
                -f64::from(arc.i) * sin - f64::from(arc.j) * cos,
            ];
            correction = 25;
        } else {
            correction -= 1;
            let new_y = (radius_vector[0] * sin_theta + radius_vector[1] * cos_theta) as f32;
            radius_vector[0] = radius_vector[0] * cos_theta - radius_vector[1] * sin_theta;
            radius_vector[1] = f64::from(new_y);
        }
        z += z_step;
        e += e_step;
        let current = [
            arc.center[0] + radius_vector[0],
            arc.center[1] + radius_vector[1],
            z,
            e,
        ];
        targets.push(current);
    }
    targets.push([
        arc.end[0],
        arc.end[1],
        arc.end[2],
        arc.start_e + arc.e_delta,
    ]);
    targets
}

/// Smooth-arc tangents (`GCodeProcessor.cpp:6344-6350` v2.5.5): tangential
/// `Vec3f` of the radial vector at the arc endpoints, in the direction of travel.
pub(in crate::project_slice::gcode_emit::processor) fn smooth_tangent(
    clockwise: bool,
    radial: [f64; 2],
) -> [f32; 3] {
    let x = radial[0] as f32;
    let y = radial[1] as f32;
    let (tx, ty) = if clockwise { (y, -x) } else { (-y, x) };
    let norm = (tx * tx + ty * ty).sqrt();
    if norm == 0.0 {
        [tx, ty, 0.0]
    } else {
        [tx / norm, ty / norm, 0.0]
    }
}
