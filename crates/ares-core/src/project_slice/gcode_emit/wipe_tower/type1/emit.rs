//! `GCode.cpp:712–1117`: Type1 append_tcr; never calls append_tcr2/set_extruder.
use super::super::super::{motion, pressure_advance, timelapse, value::Value};
use super::super::{emit::Append, filament::at, postprocess};
use super::{dynamic, templates, travel};
use crate::SliceError;

pub(in crate::project_slice::gcode_emit::wipe_tower) fn append(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    input: Append<'_>,
) -> Result<(), SliceError> {
    let Append {
        result,
        new_tool,
        z,
        context,
        geometry,
    } = input;
    if let Some(tool) = new_tool
        && tool != result.new_tool
    {
        return Err(super::super::slicing_error(
            context.traversal,
            super::super::TOOLCHANGE_MISMATCH,
        ));
    }
    let position_before_toolchange = motion::capture_toolchange_position(state);
    let output_start = output.len();
    let metadata = result.type1.as_ref().expect("Type1 result metadata");
    let outgoing_lift_mode = motion::auto_lift_type(state.options.z_hop_type);
    state.outgoing_lift_mode = Some(outgoing_lift_mode);
    let tool = new_tool.expect("Type1 final purge is not emitted");
    let tower = state.wipe_tower.as_ref().unwrap();
    let angle = if result.priming { 0.0 } else { tower.angle };
    let offset = [
        if result.priming {
            0.0
        } else {
            tower.position[0]
        } + tower.data.rib_offset[0],
        if result.priming {
            0.0
        } else {
            tower.position[1]
        } + tower.data.rib_offset[1],
    ];
    let transform = |point| {
        if result.priming {
            point
        } else {
            postprocess::transform(point, offset, angle)
        }
    };
    let start = transform(result.start);
    let end = transform(result.end);
    let change_start = transform(if metadata.tool_change {
        metadata.change_start
    } else {
        result.start
    });
    let code = postprocess::moves(result, offset, angle, &tower.offsets, tower.semm);
    let settings = &context.traversal.resolved.views.full;
    let nozzle = &metadata.nozzle_change;
    let nozzle_change =
        !nozzle.gcode.is_empty() && settings.project.print.nozzle_diameter.0.len() > 1;
    let wipe_avoid_perimeter = settings.process.print.prime_tower_skip_points.0
        && (!nozzle_change || nozzle.is_extruder_change);
    if !result.priming && metadata.finish_first {
        motion::tower::retract(output, state);
        motion::tower::travel_to(output, state, (start, |_| Ok(Vec::new())), geometry, true)?;
    }
    let current_z = state.writer_z.unwrap_or(0.0);
    let z = z.unwrap_or(current_z);
    let different_z = (z - current_z).abs() >= 1e-4;
    let sparse_skipped = super::super::sparse_layers_skipped(settings);
    let joined_below_layer = state.layer_joined && !result.priming && (current_z - z) > 1e-4;
    let compacted_below_object =
        (sparse_skipped && z >= 0.0 && f64::from(result.print_z) - z > 1e-4) || joined_below_layer;
    let defer_compacted_descend = (sparse_skipped || joined_below_layer)
        && !result.priming
        && !metadata.finish_first
        && current_z - z > 1e-4;
    if different_z && !defer_compacted_descend {
        motion::tower::change_z(
            output,
            state,
            z,
            "Travel down to the last wipe tower layer.",
            true,
        );
    }
    let (mut end_filament, close_mask) = templates::end(state, context, result.print_z)?;
    let mut retract = Vec::new();
    motion::tower::type1_retract(&mut retract, state, metadata.tool_change && !nozzle_change);
    motion::append_exclude_end(&mut retract, state);
    if nozzle_change {
        let mut before = Vec::new();
        let compact_intower_nc_travel = compacted_below_object
            && f64::from(result.print_z) - state.writer_z.expect("tower travel positions writer")
                > 1e-4;
        motion::tower::type1_travel(
            &mut before,
            state,
            transform(nozzle.start),
            geometry,
            compact_intower_nc_travel.then_some(z),
        )?;
        if !compact_intower_nc_travel && compacted_below_object {
            motion::tower::writer_z(
                &mut before,
                state,
                z,
                "Descend to compacted wipe tower z (no sparse layers)",
                false,
            );
        }
        motion::tower::type1_unretract(&mut before, state, 0.0);
        before.extend_from_slice(
            postprocess::nozzle_moves(&nozzle.gcode, nozzle.start, offset, angle).as_bytes(),
        );
        motion::tower::finish_nozzle_change(
            state,
            geometry.scale,
            transform(nozzle.end),
            nozzle.wipe_path.iter().copied().map(transform),
        );
        motion::tower::type1_retract(&mut before, state, metadata.tool_change);
        end_filament.insert_str(
            0,
            std::str::from_utf8(&before).expect("writer G-code is UTF-8"),
        );
    }
    end_filament.insert_str(
        0,
        std::str::from_utf8(&retract).expect("writer G-code is UTF-8"),
    );
    let plate_origin = state.xy_offset_f32();
    let position_before_change_gcode = std::array::from_fn(|axis| {
        let coordinate = match axis {
            0 => geometry.scale.unscale(state.last_scaled_position.0),
            _ => geometry.scale.unscale(state.last_scaled_position.1),
        };
        (coordinate + state.origin.0 * f64::from(axis == 0)
            - state.extruder_offset.0 * f64::from(axis == 0)
            + state.origin.1 * f64::from(axis != 0)
            - state.extruder_offset.1 * f64::from(axis != 0)
            - f64::from(plate_origin[axis])) as f32
    });
    let source = &context
        .traversal
        .resolved
        .views
        .runtime_gcode
        .change_filament_gcode
        .0;
    let new_physical = (at(&settings.project.gcode.filament_map.0, tool).0 - 1) as usize;
    let extruder_changes =
        state.extruder_selected && state.extruders.active_physical() != new_physical;
    let tool_may_travel = !source.is_empty() || extruder_changes;
    let mut restore_layer_z = Vec::new();
    if compacted_below_object
        && tool_may_travel
        && state.writer_z.expect("tower travel positions writer") < current_z - 1e-4
    {
        motion::tower::writer_z(
            &mut restore_layer_z,
            state,
            current_z,
            "Restore layer Z before toolchange",
            false,
        );
    }
    let mut change = String::new();
    if !source.is_empty() {
        let mut config = templates::config(state, context)?;
        dynamic::insert(
            &mut config,
            state,
            result,
            context,
            (change_start, z, geometry.scale),
        )?;
        config.insert(
            "wipe_avoid_perimeter",
            Value::option_bool(wipe_avoid_perimeter),
        );
        change = templates::render(state, "change_filament_gcode", source, tool, &mut config);
        change = super::super::super::wrap_custom_gcode_for_fan_mover(settings, change);
        change.push_str(";_FORCE_RESUME_FAN_SPEED\n");
        state.positioned = false;
        if let Some(z) = timelapse::last_motion_z(&change) {
            state.writer_z = Some(z);
        }
    }
    if result.priming || !state.extruder_selected || state.extruders.active_id() != tool {
        let mut command = Vec::new();
        motion::tool_selection::toolchange(&mut command, state, context.traversal, tool, &change);
        change.push_str(std::str::from_utf8(&command).expect("writer G-code is UTF-8"));
    }
    if let Some(before) = position_before_toolchange.as_ref() {
        motion::synchronize_toolchange_position(state, before, change.as_bytes());
    }
    let mut last_travel = Vec::new();
    if !source.is_empty() {
        let path = if wipe_avoid_perimeter {
            travel::path(
                &change,
                change_start,
                state,
                context,
                (geometry.scale, position_before_change_gcode),
            )?
        } else {
            vec![motion::tower::object_point_grid(
                change_start,
                state,
                geometry.scale,
            )]
        };
        let last_index = path.len() - 1;
        for (i, point) in path.into_iter().enumerate() {
            let mut moves = Vec::new();
            motion::tower::type1_travel_scaled(&mut moves, state, point, geometry)?;
            if i == last_index {
                last_travel = moves;
            } else {
                change.push_str(std::str::from_utf8(&moves).expect("writer G-code is UTF-8"));
            }
        }
    } else if !result.priming
        && (extruder_changes || (!nozzle_change && (!metadata.finish_first || joined_below_layer)))
    {
        // `GCode.cpp:1520-1531` (v2.5.5 b8b5b1cc): with no change G-code
        // nothing else moved the head to the tower before the first wipe.
        let point = motion::tower::object_point_grid(change_start, state, geometry.scale);
        motion::tower::type1_travel_scaled(&mut last_travel, state, point, geometry)?;
    }
    // GCode.cpp:1563–1573: contact pre-extrusion uses filament_tower_interface_pre_extrusion_length;
    // otherwise PETG with filament switcher adds 2 mm.
    let contact = result.contact && settings.process.print.enable_tower_interface_features.0;
    let extra = if contact {
        let length = crate::options::vector_at::float_def(
            &settings
                .filament
                .gcode
                .filament_tower_interface_pre_extrusion_length
                .0,
            result.new_tool,
            "filament_tower_interface_pre_extrusion_length",
        ) as f32;
        if length > 0.0 { f64::from(length) } else { 0.0 }
    } else if crate::options::vector_at::str_def(
        &settings.filament.gcode.filament_type.0,
        result.new_tool,
        "filament_type",
    ) == "PETG"
        && super::has_filament_switcher(context.traversal)
    {
        2.0
    } else {
        0.0
    };
    let mut unretract = Vec::new();
    motion::tower::type1_unretract(&mut unretract, state, extra);
    // `GCode.cpp:1577-1582`: the tower tool change publishes the new
    // persistent ids before rendering its filament start template.
    state.bbl_init_pending = false;
    let mut start_filament = templates::start(state, context, result.print_z, tool, close_mask)?;
    start_filament.push_str(std::str::from_utf8(&last_travel).expect("writer G-code is UTF-8"));
    start_filament.push_str(std::str::from_utf8(&unretract).expect("writer G-code is UTF-8"));
    if compacted_below_object {
        let mut descend = Vec::new();
        motion::tower::writer_z(
            &mut descend,
            state,
            z,
            "Descend to compacted wipe tower z (no sparse layers)",
            false,
        );
        start_filament.push_str(std::str::from_utf8(&descend).expect("writer G-code is UTF-8"));
    }
    let mut config = templates::config(state, context)?;
    // Legacy placeholders serialize the ConfigOptionString values before the motion scan.
    for (key, script) in [
        ("filament_end_gcode", end_filament.as_str()),
        (
            "restore_layer_z_before_toolchange",
            std::str::from_utf8(&restore_layer_z).expect("writer G-code is UTF-8"),
        ),
        ("change_filament_gcode", change.as_str()),
        ("filament_start_gcode", start_filament.as_str()),
    ] {
        config.insert(key, Value::String(script.to_owned()));
    }
    let text = templates::render(state, "tcr_rotated_gcode", &code, tool, &mut config);
    super::super::sparse_combination::append_height_tag(
        output,
        state,
        settings,
        result.layer_height,
        &text,
    );
    let block_start = output.len();
    output.extend_from_slice(crate::options::unescape_scalar_string(&text).as_bytes());
    let emitted = std::str::from_utf8(&output[block_start..]).expect("tower G-code is UTF-8");
    let prefix = motion::tool_selection::prefix(context.traversal);
    if motion::tool_selection::custom_changes_tool(emitted, prefix, tool) {
        state.toolchange_count += 1;
    }
    pressure_advance::append(output, state, context.traversal, tool);
    motion::tower::set_exit_position(state, geometry.scale, end);
    if different_z {
        motion::tower::change_z(
            output,
            state,
            current_z,
            "Travel back up to the topmost object layer.",
            true,
        );
    } else {
        // GCode.cpp:1652-1657 prepares the future wipe only on the same Z.
        motion::tower::prepare_wipe(
            state,
            geometry.scale,
            result.wipe_path.iter().copied().map(transform),
        );
        motion::tower::type1_retract(output, state, false);
    }
    state.use_external_mp_once = true;
    if let Some(before) = position_before_toolchange.as_ref() {
        motion::synchronize_toolchange_position(state, before, &output[output_start..]);
    }
    state.outgoing_lift_mode = None;
    Ok(())
}
