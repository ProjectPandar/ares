use std::io::Write;

use super::{
    EmitState, arc,
    features::{PathProperties, feature_comment_line_end, feature_description, is_bridge_feature},
};

pub(super) fn push_flow_comment(
    output: &mut Vec<u8>,
    gcode_comments: bool,
    feature: &str,
    safc: Option<(f64, f64)>,
) {
    if gcode_comments {
        output.extend_from_slice(b" ; ");
        output.extend_from_slice(feature_description(feature).as_bytes());
        if is_bridge_feature(feature) {
            output.extend_from_slice(b" (bridge)");
        }
        if let Some((old_e, length)) = safc {
            let _ = write!(output, " | Old Flow Value: {old_e:.5} Length: {length:.5}");
        }
    }
}

pub(super) struct XyzEmission<'a> {
    pub(super) end: arc::Point,
    pub(super) z: f64,
    pub(super) delta: f64,
    pub(super) properties: PathProperties<'a>,
    pub(super) safc_comment: Option<(f64, f64)>,
}

/// `GCodeWriter.cpp:975-1000::extrude_to_xyz`, with extrusion enabled.
pub(super) fn extrude_to_xyz(
    output: &mut Vec<u8>,
    command: XyzEmission<'_>,
    state: &mut EmitState,
) {
    let XyzEmission {
        end,
        z,
        delta,
        properties,
        safc_comment,
    } = command;
    // GCodeWriter.cpp:1423–1427 tests whether Z changed at export precision.
    let precision = state.precision();
    let quantize = |value| precision.quantize_xyz(value);
    let z_changed = state
        .writer_z
        .is_none_or(|previous| quantize(z) != quantize(previous));
    let value = coordinate(state, delta);
    let mut buf = [0_u8; 192];
    buf[..3].copy_from_slice(b"G1 ");
    let mut pos = state.write_xy_words_at(
        (&mut buf, 3),
        (end.x, end.y),
        (z_changed || state.belt.is_some()).then_some(z),
        precision,
    );
    pos = write_e_at(&mut buf, pos, state, value);
    if safc_comment.is_some() {
        output.extend_from_slice(&buf[..pos]);
        push_flow_comment(
            output,
            state.options.gcode_comments,
            properties.description_feature(),
            safc_comment,
        );
        output.push(b'\n');
    } else {
        let tail = feature_comment_line_end(
            state.options.gcode_comments,
            properties.description_feature(),
        );
        buf[pos..pos + tail.len()].copy_from_slice(tail);
        output.extend_from_slice(&buf[..pos + tail.len()]);
    }
    state.x = end.x;
    state.y = end.y;
    // `m_pos = point`: raw position advances even with an omitted Z word.
    state.record_z(z);
    state.wipe_start = Some(end);
}

pub(super) fn force_no_extrusion_segment(
    output: &mut Vec<u8>,
    end: arc::Point,
    state: &mut EmitState,
) {
    let mut buf = [0_u8; 160];
    buf[..3].copy_from_slice(b"G1 ");
    let pos = state.write_xy_words_at((&mut buf, 3), (end.x, end.y), None, state.precision());
    let tail: &[u8] = if state.options.gcode_comments {
        b" ; move inwards before retraction/seam\n"
    } else {
        b"\n"
    };
    buf[pos..pos + tail.len()].copy_from_slice(tail);
    output.extend_from_slice(&buf[..pos + tail.len()]);
    state.x = end.x;
    state.y = end.y;
    state.wipe_start = Some(end);
}

#[inline]
pub(super) fn linear_segment(
    output: &mut Vec<u8>,
    end: arc::Point,
    (length, uncut_length): (f64, f64),
    properties: PathProperties<'_>,
    state: &mut EmitState,
) {
    let raw_e = for_length(
        length,
        effective_flow_at_emission(properties, state),
        state.options.filament_flow_ratio,
        state.options.filament_area,
    );
    let (extrusion, safc_comment) =
        apply_small_area_flow(state, properties.feature, (uncut_length, length), raw_e);
    let mut buf = [0_u8; 160];
    buf[..3].copy_from_slice(b"G1 ");
    let mut pos = state.write_xy_words_at((&mut buf, 3), (end.x, end.y), None, state.precision());
    if extrusion.is_nan() || extrusion.abs() > f64::EPSILON {
        let extrusion = coordinate(state, extrusion);
        pos = write_e_at(&mut buf, pos, state, extrusion);
    }
    if safc_comment.is_some() {
        output.extend_from_slice(&buf[..pos]);
        push_flow_comment(
            output,
            state.options.gcode_comments,
            properties.description_feature(),
            safc_comment,
        );
        output.push(b'\n');
    } else {
        let tail = feature_comment_line_end(
            state.options.gcode_comments,
            properties.description_feature(),
        );
        buf[pos..pos + tail.len()].copy_from_slice(tail);
        output.extend_from_slice(&buf[..pos + tail.len()]);
    }
    state.x = end.x;
    state.y = end.y;
    state.wipe_start = Some(end);
}

/// `GCode.cpp:10074-10080,10136-10142,10160-10166,10284-10290`: apply SAFC and
/// return `(modified_e, Some((old_e, comment_length)))` when verbose comments
/// are enabled and flow changed.
#[inline]
pub(super) fn apply_small_area_flow(
    state: &EmitState,
    feature: &str,
    (curve_length, comment_length): (f64, f64),
    raw_e: f64,
) -> (f64, Option<(f64, f64)>) {
    let modified = raw_e * small_area_multiplier(state, feature, curve_length);
    let comment = (state.options.gcode_comments && raw_e > 0.0 && raw_e != modified)
        .then_some((raw_e, comment_length));
    (modified, comment)
}

fn small_area_multiplier(state: &EmitState, feature: &str, length: f64) -> f64 {
    if !state
        .small_area_gate
        .needs(feature, state.path_on_first_layer())
    {
        return 1.0;
    }
    state
        .small_area_flow
        .multiplier_for_feature(feature, state.path_on_first_layer(), length)
}

#[inline(always)]
fn write_e_at(buf: &mut [u8], pos: usize, state: &mut EmitState, coordinate: f64) -> usize {
    buf[pos] = b' ';
    buf[pos + 1] = b'E';
    let value = e_to_emit(state, coordinate);
    state.precision().write_extrusion_at(buf, pos + 2, value)
}

pub(super) fn push_e(output: &mut Vec<u8>, state: &mut EmitState, coordinate: f64) {
    let mut buf = [0_u8; 36];
    let len = write_e_at(&mut buf, 0, state, coordinate);
    output.extend_from_slice(&buf[..len]);
}

pub(super) fn format_e(state: &mut EmitState, coordinate: f64) -> String {
    let value = e_to_emit(state, coordinate);
    state.precision().extrusion(value)
}

fn e_to_emit(state: &mut EmitState, coordinate: f64) -> f64 {
    let carry_rounding = state.precision().0 && state.options.use_relative_e_distances;
    state.extruder.e_to_emit(coordinate, carry_rounding)
}

pub(super) fn coordinate(state: &mut EmitState, delta: f64) -> f64 {
    // `Extruder::extrude`: relative E resets the axis, not absolute usage.
    if state.options.use_relative_e_distances {
        state.extruder.e_position = 0.0;
    }
    state.extruder.e_position += delta;
    // Mirror Orca's `Extruder::extrude()`: `m_absolute_E += dE` for any
    // sign, and negative `dE` accumulates into `m_retracted`. With
    // `single_extruder_multi_material` (share extruder) `used_filament()`
    // returns the signed `m_absolute_E`; otherwise `m_absolute_E +
    // m_retracted`. Template output never calls this.
    state.extruder.filament_used += delta;
    if delta < 0.0 {
        state.extruder.retracted_amount -= delta;
    }
    if state.options.use_relative_e_distances {
        delta
    } else {
        state.extruder.e_position
    }
}

/// `GCode.cpp:9475–9506`: one effective flow for extrusion, speed caps and PA.
pub(super) fn effective_flow(
    properties: PathProperties<'_>,
    options: &super::MotionOptions,
    on_first_layer: bool,
) -> f64 {
    let mut flow = properties.mm3_per_mm * options.print_flow_ratio;
    flow *= options.filament_flow_ratio;
    if properties.feature == "Top surface" {
        flow *= options.top_solid_infill_flow_ratio;
    } else if properties.feature == "Bottom surface" {
        flow *= options.bottom_solid_infill_flow_ratio;
    } else if properties.feature == "Internal Bridge" {
        flow *= options.internal_bridge_flow;
    } else if let Some(slope) = properties.slope {
        flow *= slope.flow_ratio;
    }
    if options.set_other_flow_ratios {
        flow *= match properties.feature {
            "Outer wall" => options.outer_wall_flow_ratio,
            "Inner wall" => options.inner_wall_flow_ratio,
            "Overhang wall" => options.overhang_flow_ratio,
            "Sparse infill" => options.sparse_infill_flow_ratio,
            "Internal solid infill" => options.internal_solid_infill_flow_ratio,
            "Gap infill" => options.gap_fill_flow_ratio,
            "Support" => options.support_flow_ratio,
            "Support interface" => options.support_interface_flow_ratio,
            _ => 1.0,
        };
        if on_first_layer && !matches!(properties.feature, "Brim" | "Skirt") {
            flow *= options.first_layer_flow_ratio;
        }
    }
    flow
}

/// GCode.cpp:6479-6480 applies the live object ratio after print/filament flow.
pub(super) fn effective_flow_at_emission(properties: PathProperties<'_>, state: &EmitState) -> f64 {
    let flow = effective_flow(properties, &state.options, state.path_on_first_layer());
    let flow = if properties.feature == "Brim" {
        flow * state.current_brim_flow_ratio
    } else {
        flow
    };
    state.mixed_sublayer.map_or(flow, |layer| flow * layer.flow)
}

pub(super) fn for_length(
    length: f64,
    effective_mm3_per_mm: f64,
    filament_flow_ratio: f64,
    filament_area: f64,
) -> f64 {
    let mut e_per_mm3 = filament_flow_ratio;
    e_per_mm3 /= filament_area;
    let mut e_per_mm = e_per_mm3 * effective_mm3_per_mm;
    e_per_mm /= filament_flow_ratio;
    e_per_mm * length
}

pub(super) fn speed(
    output: &mut Vec<u8>,
    state: &EmitState,
    feedrate: f64,
    properties: PathProperties<'_>,
) {
    let mut buf = [0_u8; 96];
    buf[..4].copy_from_slice(b"G1 F");
    let pos = state.feedrate.write_at(&mut buf, 4, feedrate);
    let tail: &[u8] = if properties.feature == "Outer wall" {
        b";_EXTRUDE_SET_SPEED;_EXTERNAL_PERIMETER\n"
    } else {
        b";_EXTRUDE_SET_SPEED\n"
    };
    buf[pos..pos + tail.len()].copy_from_slice(tail);
    output.extend_from_slice(&buf[..pos + tail.len()]);
}
