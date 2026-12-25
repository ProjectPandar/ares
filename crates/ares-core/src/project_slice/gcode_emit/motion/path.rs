mod adaptive_pa;
mod avoid_crossing;
mod belt_split;
mod constant;
pub(super) mod contour;
mod retraction;
pub(in crate::project_slice::gcode_emit) use retraction::ContainmentCache;
pub(in crate::project_slice::gcode_emit) mod role_change;
mod start_travel;
pub(super) use start_travel::{TowerTravelZ, tower_travel};
mod travel_emit;
pub(super) use travel_emit::{xy_with_comment, xyz_with_comment};
mod variable;

#[allow(unused_imports)]
pub(super) use avoid_crossing::build_boundary;
pub(in crate::project_slice::gcode_emit) use avoid_crossing::{Boundary, route_origin_external};
pub(super) use belt_split::WipeMode;
use belt_split::{populate_gcode_points, record_wipe};

use super::{
    EmitState, LayerGeometry, arc, clip, extrusion, fan, features::PathProperties,
    features::role_id, overhang, set_accel_and_jerk,
};

pub(super) const SOURCE_EPSILON_MM: f64 = 1e-4;

pub(super) fn emit(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    properties: PathProperties<'_>,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    emit_with_speed(output, points, (properties, None), geometry, state)
}

pub(super) fn emit_with_speed(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    (properties, speed): (PathProperties<'_>, Option<f64>),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    emit_subpath(
        output,
        points,
        (properties, speed, WipeMode::ReplaceState),
        geometry,
        state,
    )
}

pub(super) fn emit_subpath(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    (properties, speed, wipe_mode): (PathProperties<'_>, Option<f64>, WipeMode),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    let Some(mut profile) = properties.explicit_z else {
        return emit_inner(
            output,
            points,
            (properties, speed, false, wipe_mode),
            geometry,
            state,
        );
    };
    let clipped = contour::clipped(
        profile.points,
        properties.end_clip / geometry.scale.factor(),
    );
    profile.points = &clipped;
    let properties = PathProperties {
        explicit_z: Some(profile),
        end_clip: 0.0,
        ..properties
    };
    emit_inner(
        output,
        clipped.iter().map(|p| (p.x, p.y)),
        (properties, speed, false, wipe_mode),
        geometry,
        state,
    )
}

pub(super) fn emit_force_no_extrusion(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    properties: PathProperties<'_>,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    emit_inner(
        output,
        points,
        (properties, None, true, WipeMode::ReplaceState),
        geometry,
        state,
    )
}

fn emit_inner(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    (properties, requested_speed, force_no_extrusion, wipe_mode): belt_split::PathRequest<'_>,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    let mut scaled_points = std::mem::take(&mut state.path_scratch.scaled_points);
    scaled_points.clear();
    scaled_points.extend(points);
    clip::clip_end(
        &mut scaled_points,
        properties.end_clip / geometry.scale.factor(),
    );
    if let Some(bands) = state.belt_bands
        && scaled_points.len() > 1
        && properties.slope.is_none()
        && properties.explicit_z.is_none()
        && properties.feature != "Brim"
    {
        return belt_split::emit(
            output,
            scaled_points,
            (properties, requested_speed, force_no_extrusion, wipe_mode),
            geometry,
            (bands, state),
        );
    }
    let result = emit_piece(
        output,
        &scaled_points,
        (
            properties,
            requested_speed,
            force_no_extrusion,
            &[],
            wipe_mode,
        ),
        geometry,
        state,
    );
    scaled_points.clear();
    state.path_scratch.scaled_points = scaled_points;
    result
}

fn emit_piece(
    output: &mut Vec<u8>,
    scaled_points: &[(i64, i64)],
    (properties, requested_speed, force_no_extrusion, uncut_lengths, wipe_mode): belt_split::PieceEmission<'_>,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    let role = role_id(properties.feature);
    let role_changed = state.last_extrusion_role != Some(role);
    let Some((&first_scaled, &last_scaled)) = scaled_points.first().zip(scaled_points.last())
    else {
        return Ok(());
    };
    let mut local_points = std::mem::take(&mut state.path_scratch.local_points);
    local_points.clear();
    local_points.extend(
        scaled_points
            .iter()
            .map(|&(x, y)| (geometry.scale.unscale(x), geometry.scale.unscale(y))),
    );
    // Upstream `clip_fitting_end` mutates `polyline.points.back()` to the
    // projected arc endpoint (`Polyline.cpp:714-718`) BEFORE
    // `extrude_path` stores `m_wipe.path = path.polyline.to_polyline()`
    // (`GCode.cpp:6111`) and `set_last_pos(path.last_point())`
    // (`GCode.cpp:7259`) — so the wipe path and last_pos both see the
    // projected endpoint, not the pre-clip tail.
    let mut fitting = std::borrow::Cow::Borrowed(properties.fitting);
    let mut last_scaled = last_scaled;
    if properties.end_clip > 0.0 {
        let pre_projected = local_points.last().copied();
        arc::clip_fitting_end(&mut local_points, fitting.to_mut(), geometry.scale);
        if let Some(&projected) = local_points.last()
            && Some(projected) != pre_projected
        {
            last_scaled = (
                (projected.0 / geometry.scale.factor()).round() as i64,
                (projected.1 / geometry.scale.factor()).round() as i64,
            );
        }
    }

    let (acceleration, configured_speed) = properties.kinematics(state, requested_speed);
    // GCode.cpp:9520–9523,9696–9708 uses emitted flow for both caps.
    let volumetric_speed_limit = state.options.max_volumetric_speed
        / extrusion::effective_flow_at_emission(properties, state);
    let capped_speed = if configured_speed.is_finite() && state.options.max_volumetric_speed > 0.0 {
        configured_speed.min(volumetric_speed_limit)
    } else {
        configured_speed
    };
    let original_speed = properties.resonance_avoided(&state.options, capped_speed);
    let path_on_first_layer = state.path_on_first_layer();
    let estimated = overhang::estimate(
        overhang::EstimateRequest {
            points: &local_points,
            properties,
            geometry,
            options: &state.options,
            on_first_layer: path_on_first_layer,
            object_layer_over_raft: state.object_layer_over_raft,
            original_speed,
            volumetric_speed_limit,
        },
        &mut state.path_scratch.overhang,
    );
    let path_overhang_fan_active = estimated.is_some_and(|estimate| estimate.fan_active);
    let processed = estimated
        .filter(|estimate| estimate.segmented)
        .map(|_| std::mem::take(&mut state.path_scratch.overhang.processed));
    let mut points = populate_gcode_points(&local_points, processed.as_deref(), state);
    // Source travels to the raw path start before overhang processing quantizes its points.
    let Some(&(first_local_x, first_local_y)) = local_points.first() else {
        if let Some(mut processed) = processed {
            processed.clear();
            state.path_scratch.overhang.processed = processed;
        }
        local_points.clear();
        state.path_scratch.local_points = local_points;
        points.clear();
        state.path_scratch.points = points;
        return Ok(());
    };
    let (first_x, first_y) = (
        first_local_x + state.origin.0 - state.extruder_offset.0,
        first_local_y + state.origin.1 - state.extruder_offset.1,
    );
    start_travel::emit(
        output,
        state,
        start_travel::Request {
            first_scaled,
            force_no_extrusion,
            first_x,
            first_y,
            properties,
            geometry,
        },
    )?;
    // Acceleration/jerk emit BEFORE the custom role-change hooks
    // (`GCode.cpp:6460-6464` before `:6745-6770`) so a hook can
    // override them.
    let jerk = properties.jerk(state);
    set_accel_and_jerk(output, state, acceleration, jerk, false);
    // `_extrude`'s custom role-change gcode fires AFTER the approach
    // travel/unretract, before the marker block (`GCode.cpp:6745-6770`);
    // context = extrusion_role/last_extrusion_role names +
    // `layer_num = m_layer_index + 1`, `layer_z = print_z`.
    if role_changed
        && (!state.options.role_change_machine.is_empty()
            || !state.options.role_change_process.is_empty()
            || !state.options.role_change_filament.is_empty())
    {
        role_change::emit(output, role, state);
    }
    if state.extrusion_role_markers && role_changed {
        use std::io::Write;
        let _ = writeln!(output, ";_EXTRUSION_ROLE:{role}");
    }
    if role_changed {
        state.last_extrusion_role = Some(role);
    }
    let previous_extrusion_feedrate = state.extrusion_feedrate;
    state.extrusion_feedrate = processed
        .as_ref()
        .map_or(original_speed, |points| points[0].speed)
        * 60.0;
    // `GCode.cpp:7255-7257`: the lift-eligibility role snapshot excludes
    // gap fill — tracked separately from the `;TYPE:` feature tracker and
    // updated for EVERY emitted extrusion path, not only feature changes.
    if properties.feature != "Gap infill" {
        state.last_notgapfill_feature = Some(properties.feature);
    }
    // `GCode.cpp:6782–6802`: tower markers bypass the live width/height cache.
    let last_was_tower = state.last_feature == Some("Prime tower");
    if state.last_feature != Some(properties.feature) {
        state.tags.push_feature_line(output, properties.feature);
        state.last_feature = Some(properties.feature);
    }
    if last_was_tower || state.last_width != Some(properties.width) {
        state
            .tags
            .push_width_line(output, f64::from(properties.width));
        state.last_width = Some(properties.width);
    }
    let effective_height = state
        .mixed_sublayer
        .map_or(properties.height, |layer| layer.height as f32);
    if last_was_tower
        || state
            .last_height
            .is_none_or(|height| (height - effective_height).abs() > 0.000_1)
    {
        state
            .tags
            .push_height_line(output, f64::from(effective_height));
        state.last_height = Some(effective_height);
    }
    let evaluated = adaptive_pa::tag(output, state, properties, acceleration, role_changed);
    if processed.is_none() && !evaluated {
        adaptive_pa::ramp(
            output,
            state,
            properties,
            acceleration,
            adaptive_pa::Ramp::Constant {
                previous: previous_extrusion_feedrate,
                next: state.extrusion_feedrate,
            },
        );
    }
    extrusion::speed(output, state, state.extrusion_feedrate, properties);
    state.current_feedrate = state.extrusion_feedrate;
    // `GCode.cpp:7115`: sloped paths run through the same processed
    // `extrude_path` loop when `estimate` produced `new_points` — the
    // `sloped` flag only changes the per-segment emission to
    // `extrude_to_xyz` (`GCode.cpp:7242-7248`), the delta-60
    // `set_speed`/`last_set_speed` tracking is identical.
    if let Some(mut processed) = processed {
        variable::emit(variable::Emission {
            output,
            points: &points,
            wipe_points: &local_points,
            processed: &processed,
            original_speed,
            acceleration,
            force_no_extrusion,
            properties,
            timelapse_context: geometry.timelapse_context,
            state,
        })?;
        processed.clear();
        state.path_scratch.overhang.processed = processed;
        state.last_scaled_position = last_scaled;
        state.last_position_defined = true;
        state.pending_start_position = None;
        if properties.explicit_z.is_none() {
            state.scarf_z = Some(state.layer_z);
        }
        output.extend_from_slice(b";_EXTRUDE_END\n");
    } else if properties.explicit_z.is_some() {
        contour::emit(
            output,
            &points,
            (properties, path_overhang_fan_active),
            geometry,
            state,
        )?;
        state.last_scaled_position = last_scaled;
        state.last_position_defined = true;
        state.pending_start_position = None;
    } else if properties.slope.is_some() {
        // Non-processed sloped path (`GCode.cpp:6992`): constant speed F
        // with Z-interpolated segments.
        fan::update_for_constant_path(output, properties, path_overhang_fan_active, state);
        super::scarf::emit_segments(
            output,
            (&points, &local_points),
            properties,
            state,
            geometry.timelapse_context,
        )?;
        output.extend_from_slice(b";_EXTRUDE_END\n");

        state.last_scaled_position = last_scaled;
        state.last_position_defined = true;
        state.pending_start_position = None;
    } else {
        constant::emit(constant::Emission {
            output,
            points: &points,
            local_points: &local_points,
            timelapse_context: geometry.timelapse_context,
            uncut_lengths,
            scaled: (scaled_points, geometry.scale),
            fitting: &fitting,
            last_scaled,
            path_overhang_fan_active,
            force_no_extrusion,
            properties,
            state,
        })?;
    }
    record_wipe(&local_points, wipe_mode, state);
    local_points.clear();
    state.path_scratch.local_points = local_points;
    points.clear();
    state.path_scratch.points = points;
    Ok(())
}
