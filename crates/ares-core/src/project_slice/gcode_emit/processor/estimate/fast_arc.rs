//! Single-pass zero-allocation streaming fast path for `G2 `/`G3 ` arc lines
//! in `Estimate::record`.

use super::{
    super::{
        exclusion_volume_check::ExclusionRecordedMotion,
        motion::{
            SmoothArc,
            arc::{admits, center_from_radius, smooth_tangent, sweep},
        },
        motion_util::{MMMIN_TO_MMSEC, strtod_word},
        moves::RecordedMotion,
        used_filaments::UsedFilaments,
    },
    Metadata,
    fast_linear::{FastLinearContext, record_extruding_pa_bounds},
};
use crate::{GCodeFlavor, geometry::arc_welder::arc_discretization_steps};

#[derive(Clone, Copy, Default)]
struct ArcWords {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    e: Option<f64>,
    f: Option<f64>,
    i: Option<f64>,
    j: Option<f64>,
    r: Option<f64>,
}

#[inline]
fn scan_arc_line(line: &str) -> Option<(ArcWords, Option<&str>)> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut idx = 3;
    let mut words = ArcWords::default();
    let mut comment = None;
    while idx < len {
        let b = bytes[idx];
        if b == b' ' || b == b'\t' {
            idx += 1;
            continue;
        }
        if b == b';' {
            comment = Some(&line[idx + 1..]);
            break;
        }
        if b == b'\r' || b == b'\n' || b == b'\0' {
            comment = line[idx + 1..].split_once(';').map(|(_, rest)| rest);
            break;
        }
        if b == b'P' {
            return None;
        }
        let val_start = idx + 1;
        idx += 1;
        while idx < len {
            let c = bytes[idx];
            if c == b' ' || c == b'\t' || c == b';' || c == b'\r' || c == b'\n' || c == b'\0' {
                break;
            }
            idx += 1;
        }
        if matches!(b, b'X' | b'Y' | b'Z' | b'E' | b'F' | b'I' | b'J')
            && let Some(v) = crate::project_slice::gcode_emit::emit_helpers::parse_f64_fast(
                &bytes[val_start..idx],
                false,
            )
        {
            match b {
                b'X' => words.x = Some(v),
                b'Y' => words.y = Some(v),
                b'Z' => words.z = Some(v),
                b'E' => words.e = Some(v),
                b'F' => words.f = Some(f64::from(v as f32)),
                b'I' => words.i = Some(f64::from(v as f32)),
                b'J' => words.j = Some(f64::from(v as f32)),
                _ => words.r = Some(f64::from(v as f32)),
            }
        }
    }
    Some((words, comment))
}

#[inline]
pub(super) fn try_record<'a>(
    index: usize,
    line: &str,
    ctx: &mut FastLinearContext<'_, 'a>,
) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 3
        || bytes[0] != b'G'
        || (bytes[1] != b'2' && bytes[1] != b'3')
        || (bytes[2] != b' ' && bytes[2] != b'\t')
        || ctx.state.units != 1.0
        || ctx.state.origin != [0.0; 4]
        || !admits(line)
    {
        return false;
    }
    let is_g2 = bytes[1] == b'2';
    let Some((mut words, comment)) = scan_arc_line(line) else {
        return false;
    };
    words.r = strtod_word(line, 'R');
    let start = ctx.state.position;
    let start_e = ctx.state.e_position;
    let units = f64::from(ctx.state.units);
    let mut next = start;
    for (axis, word_val) in [words.x, words.y, words.z].into_iter().enumerate() {
        if let Some(value) = word_val {
            let value = value * units;
            next[axis] = if ctx.state.relative {
                start[axis] + value
            } else {
                ctx.state.origin[axis] + value
            };
        }
    }
    if (next[0] - start[0]).abs() < 1.0e-4 && (next[1] - start[1]).abs() < 1.0e-4 {
        return false;
    }
    let (i, j) = match words.r.filter(|&r| r != 0.0) {
        Some(r) => {
            let Some(center) =
                center_from_radius([start[0], start[1]], [next[0], next[1]], r as f32, !is_g2)
            else {
                return false;
            };
            (
                (f64::from(center[0]) - start[0]) as f32,
                (f64::from(center[1]) - start[1]) as f32,
            )
        }
        None => (words.i.unwrap_or(0.0) as f32, words.j.unwrap_or(0.0) as f32),
    };
    let center = [start[0] + f64::from(i), start[1] + f64::from(j)];
    let start_radius = [start[0] - center[0], start[1] - center[1]];
    let end_radius = [next[0] - center[0], next[1] - center[1]];
    let radius = (start_radius[0] * start_radius[0] + start_radius[1] * start_radius[1]).sqrt();
    if radius <= f64::EPSILON {
        return false;
    }
    let sweep = sweep(start_radius, end_radius, is_g2);
    if radius * sweep.abs() <= 1.0e-9 {
        return false;
    }

    if let Some(comment) = comment
        && UsedFilaments::comment_may_have_tag(comment)
    {
        ctx.used_filaments
            .comment_tags(comment, ctx.filaments.selection().1);
    }
    let next_e = match words.e.map(|value| value * units) {
        Some(value) if ctx.state.relative || ctx.state.e_relative => start_e + value,
        Some(value) => ctx.state.origin[3] + value,
        None => start_e,
    };
    let e_delta = next_e - start_e;
    let mut rec_start = [start[0], start[1], start[2], start_e];
    ctx.recorder.machine(ctx.state);
    let first_layer = ctx.recorder.is_first_layer();

    if let Some(value) = words.f {
        ctx.state.feedrate = f64::from(value as f32 * MMMIN_TO_MMSEC);
    }
    ctx.state.position = next;
    ctx.state.e_position = next_e;
    if words.f.is_some() {
        ctx.recorder.set_feedrate(ctx.state.feedrate, true);
    }

    let marlin = ctx.state.gcode_flavor == GCodeFlavor::MarlinFirmware;
    let segments = if marlin {
        let radius_mm = (i * i + j * j).sqrt();
        let segment_mm = (8.0_f32 * radius_mm * 0.02)
            .sqrt()
            .min(ctx.state.feedrate as f32 * (1.0 / 50.0))
            .clamp(0.1, 2.0);
        let flat_mm = (f64::from(radius_mm) * sweep.abs()) as f32;
        ((flat_mm / segment_mm + 0.8) as usize).max(1)
    } else {
        arc_discretization_steps(radius, sweep.abs(), 0.0125).max(1)
    };
    let arc_internal = segments - 1;
    let smooth =
        (ctx.state.bbl_printer && ctx.state.gcode_flavor != GCodeFlavor::Klipper).then(|| {
            SmoothArc {
                radius: radius as f32,
                start_tangent: smooth_tangent(is_g2, start_radius),
                end_tangent: smooth_tangent(is_g2, end_radius),
                first_chord: true,
                last_chord: false,
            }
        });
    let base_id = *ctx.g1_line_id + 1;
    let mut prev = [start[0], start[1], start[2], start_e];
    let mut seam_pos = start;
    let axis_known = ctx.state.axis_position_known;

    let mut emit_segment = |seg_idx: usize, end: [f64; 4]| {
        let segment_start = prev;
        let delta = [
            end[0] - prev[0],
            end[1] - prev[1],
            end[2] - prev[2],
            end[3] - prev[3],
        ];
        prev = end;
        let Some(mut block) = ctx.state.segment_block(delta) else {
            return;
        };
        block.smooth_arc = smooth.map(|mut smooth| {
            smooth.first_chord = seg_idx == 0;
            smooth.last_chord = seg_idx == arc_internal;
            smooth
        });
        ctx.exclusion.check_recorded(
            &*ctx.state,
            &*ctx.filaments,
            ExclusionRecordedMotion {
                start: rec_start,
                end,
                start_axis_known: axis_known,
                end_axis_known: axis_known,
                source: index + 1,
                move_id: ctx.recorder.move_count(),
                homing: false,
            },
        );
        let has_xy = block.delta[0] != 0.0 || block.delta[1] != 0.0;
        let extruding = !ctx.state.wiping && block.delta[3] > 0.0;
        if extruding || (ctx.used_filaments.tracks_retraction() && block.delta[3] != 0.0) {
            ctx.used_filaments
                .motion(block.delta, false, ctx.state.wiping, ctx.filaments);
        }
        if extruding {
            if let Some(tracker) = ctx.printable_area.as_mut() {
                tracker.motion(block.delta, segment_start, end, ctx.filaments.selection().1);
            }
            record_extruding_pa_bounds(ctx, end, has_xy);
        }
        let seam_end = [
            seam_pos[0] + block.delta[0],
            seam_pos[1] + block.delta[1],
            seam_pos[2] + block.delta[2],
        ];
        seam_pos = seam_end;
        let seam = ctx.seams.associate(extruding && has_xy, seam_end);
        let eligible = (!block.e_only || ctx.state.wiping) && seam.is_none();
        let vertex = ctx.recorder.next_vertex();
        let rewritten = ctx.recorder.motion(RecordedMotion {
            source: index + 1,
            start: rec_start,
            end,
            wiping: ctx.state.wiping,
            linear: false,
            seam,
        });
        ctx.recorder.queue_block(vertex);
        ctx.timing.push(
            &block,
            Metadata {
                id: base_id + seg_idx,
                remaining: arc_internal - seg_idx,
                prepare: ctx.prepare_stage,
                first_layer,
                eligible,
            },
            ctx.recorder,
        );
        if seg_idx == arc_internal
            && let Some(z) = rewritten
        {
            ctx.state.position[2] = z;
            ctx.seams.set_last_vertex_z(z);
        }
        rec_start = end;
    };

    if marlin {
        let inv_segments = 1.0_f32 / segments as f32;
        let theta = sweep as f32 * inv_segments;
        let cos_theta = theta.cos();
        let sin_theta = theta.sin();
        let z_step = ((next[2] - start[2]) * f64::from(inv_segments)) as f32;
        let e_step = (e_delta as f32) * inv_segments;
        let mut rvec = [-i, -j];
        let mut correction = 25;
        let mut z = start[2];
        let mut e = start_e;
        for seg_idx in 0..arc_internal {
            let segment = seg_idx + 1;
            correction -= 1;
            if correction == 0 {
                correction = 25;
                let (sin, cos) = (theta * segment as f32).sin_cos();
                rvec = [-i * cos + j * sin, -i * sin - j * cos];
            } else {
                let new_y = rvec[0] * sin_theta + rvec[1] * cos_theta;
                rvec[0] = rvec[0] * cos_theta - rvec[1] * sin_theta;
                rvec[1] = new_y;
            }
            z += f64::from(z_step);
            e += f64::from(e_step);
            emit_segment(
                seg_idx,
                [
                    center[0] + f64::from(rvec[0]),
                    center[1] + f64::from(rvec[1]),
                    z,
                    e,
                ],
            );
        }
    } else {
        let inv_segments = 1.0 / segments as f64;
        let theta = sweep * inv_segments;
        let z_step = (next[2] - start[2]) * inv_segments;
        let e_step = f64::from(e_delta as f32) * inv_segments;
        let squared_theta = theta * theta;
        let cos_theta = 1.0 - 0.5 * squared_theta;
        let sin_theta = theta - squared_theta * theta / 6.0;
        let mut radius_vector = start_radius;
        let mut correction = 25;
        let mut z = start[2];
        let mut e = start_e;
        for seg_idx in 0..arc_internal {
            let segment = seg_idx + 1;
            if correction == 0 {
                let (sin, cos) = (segment as f64 * theta).sin_cos();
                radius_vector = [
                    -f64::from(i) * cos + f64::from(j) * sin,
                    -f64::from(i) * sin - f64::from(j) * cos,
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
            emit_segment(
                seg_idx,
                [
                    center[0] + radius_vector[0],
                    center[1] + radius_vector[1],
                    z,
                    e,
                ],
            );
        }
    }
    emit_segment(arc_internal, [next[0], next[1], next[2], start_e + e_delta]);
    ctx.state.update_position_known_from_axes([
        words.x.is_some(),
        words.y.is_some(),
        words.z.is_some(),
    ]);
    *ctx.g1_line_id = base_id + arc_internal;
    true
}
