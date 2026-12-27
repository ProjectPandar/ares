//! `GCode.cpp:1118–1396`, `WipeTowerIntegration::append_tcr2`.
use super::super::{
    motion, placeholders, pressure_advance, template, timelapse, tool_transition, value::Value,
};
use super::{
    filament::at, generator::use_gap_wall, interface_temperature, last_position, postprocess,
    result::ToolChangeResult, tower_gap,
};
use crate::SliceError;

pub(super) struct Append<'a> {
    pub(super) result: &'a ToolChangeResult,
    pub(super) new_tool: Option<usize>,
    pub(super) z: Option<f64>,
    pub(super) context: timelapse::Context<'a>,
    pub(super) geometry: motion::LayerGeometry<'a>,
}

pub(super) fn append(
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
            "Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it didn't expect.".to_owned(),
        ));
    }
    let position_before_toolchange = motion::capture_toolchange_position(state);
    let output_start = output.len();
    let tower = state.wipe_tower.as_ref().expect("active tower integration");
    let (position, angle) = (tower.position, tower.angle);
    let rib_offset = tower.data.rib_offset;
    // `WipeTowerIntegration::transform_wt2_pt` (`GCode.cpp:1003-1007`): the tower-local rib
    // offset rotates with the tower.
    let transform_wt2_pt = |point: [f32; 2]| {
        postprocess::transform(
            [point[0] + rib_offset[0], point[1] + rib_offset[1]],
            position,
            angle,
        )
    };
    // Priming lines are absolute bed moves (`GCode.cpp:1673-1681`).
    let (start, end, translation, rotation) = if result.priming {
        (result.start, result.end, [0.0; 2], 0.0)
    } else {
        (
            transform_wt2_pt(result.start),
            transform_wt2_pt(result.end),
            postprocess::transform(rib_offset, position, angle),
            angle,
        )
    };
    let mut code = postprocess::moves(result, translation, rotation, &tower.offsets, tower.semm);
    motion::tower::unlift(output, state);
    let current_z = state.writer_z.unwrap_or(0.0);
    let z = z.unwrap_or(current_z);
    let needs_change = !state.extruder_selected || new_tool != Some(state.extruders.active_id());
    let will_go_down = (z - current_z).abs() >= 1e-4;
    let settings = &context.traversal.resolved.views.full;
    let initial_fi = motion::tool_selection::active_filament_config_index(
        state,
        context.traversal,
        result.initial_tool,
    );
    let ramming = settings.printer.gcode.single_extruder_multi_material.0
        || crate::options::vector_at::bool_def(
            &settings.filament.gcode.filament_multitool_ramming.0,
            initial_fi,
            "filament_multitool_ramming",
        );
    let should_travel = !result.priming
        && (result.force_travel
            || !needs_change
            || will_go_down
            || ramming
            || settings.printer.gcode.tool_change_on_wipe_tower.0);
    let travel_to_tower_now = should_travel || state.layer_change_travel_pending;
    if travel_to_tower_now {
        let route = |state: &motion::EmitState| {
            if result.priming || !state.last_position_defined {
                return Ok(Vec::new());
            }
            let start_wipe_pos = motion::tower::object_point_grid(start, state, geometry.scale);
            let route_start = [state.last_scaled_position.0, state.last_scaled_position.1];
            tower_gap::waypoints(
                state,
                context,
                [route_start, start_wipe_pos],
                transform_wt2_pt,
                geometry.scale,
            )
        };
        motion::tower::approach_retract(output, state);
        motion::tower::travel_to(output, state, start, route, geometry)?;
    }
    if will_go_down {
        motion::tower::change_z(
            output,
            state,
            z,
            "Travel down to the last wipe tower layer.",
        );
    }
    let mut change = Vec::new();
    let mut restore_layer_z = Vec::new();
    let mut deretraction = Vec::new();
    let mut override_temperature = None;
    if result.priming || (new_tool.is_some() && needs_change) {
        if ramming {
            state.wipe_path.clear();
            state.wipe_start = None;
        }
        let tool = new_tool.expect("priming retains the new tool");
        if settings.process.print.enable_tower_interface_features.0 && result.contact {
            let temperature = crate::options::vector_at::int_def(
                &settings
                    .filament
                    .gcode
                    .filament_tower_interface_print_temp
                    .0,
                tool,
                "filament_tower_interface_print_temp",
            );
            let temperature = if temperature == -1 {
                let fi = motion::tool_selection::active_filament_config_index(
                    state,
                    context.traversal,
                    tool,
                );
                crate::options::vector_at::int_def(
                    &settings.filament.print.nozzle_temperature_range_high.0,
                    fi,
                    "nozzle_temperature_range_high",
                )
            } else {
                temperature
            };
            override_temperature = (temperature > 0).then_some(temperature);
        }
        let new_physical = (at(&settings.project.gcode.filament_map.0, tool).0 - 1) as usize;
        let tool_may_travel = !context
            .traversal
            .resolved
            .views
            .runtime_gcode
            .change_filament_gcode
            .0
            .is_empty()
            || (state.extruder_selected && state.extruders.active_physical() != new_physical);
        if will_go_down && tool_may_travel && settings.process.print.enable_prime_tower.0 {
            motion::tower::writer_z(
                &mut restore_layer_z,
                state,
                current_z,
                "Restore layer Z before toolchange",
                false,
            );
        }
        tool_transition::tower(
            &mut change,
            state,
            context,
            tool_transition::TowerChange {
                filament: tool,
                print_z: f64::from(result.print_z),
                priming: result.priming,
                temperature_override: override_temperature,
            },
        )?;
        if !travel_to_tower_now && !result.priming && use_gap_wall(&settings.process.print) {
            append_entry_travel(&mut change, state, start, transform_wt2_pt, &input)?;
        }
        if settings.process.print.enable_prime_tower.0 {
            motion::tower::restore_z(&mut deretraction, state, z);
        }
    }
    let mut change = String::from_utf8(change).expect("toolchange G-code is UTF-8");
    if let Some(temperature) = override_temperature {
        let tool = new_tool.expect("temperature override belongs to a toolchange");
        let fi =
            motion::tool_selection::active_filament_config_index(state, context.traversal, tool);
        let temperatures = if state.on_first_layer || result.print_z.abs() < 1e-4 {
            &settings.filament.print.nozzle_temperature_initial_layer.0
        } else {
            &settings.filament.print.nozzle_temperature.0
        };
        (change, code) = interface_temperature::rewrite(
            &change,
            &code,
            tool,
            (at(temperatures, fi).0, temperature),
            &settings.printer.gcode,
        );
    }
    let mut config = placeholders::base_config(
        context.traversal,
        context.metadata,
        (
            context.first_layer_bounds,
            state.first_layer_center,
            state.in_head_wrap_detect_zone,
        ),
        Some(&state.template_rng),
        (
            state.total_layer_count,
            state.writer_temperatures,
            state.initial_filaments.non_support(),
        ),
    )?;
    motion::refresh_writer_state(&mut config, state);
    config.insert("change_filament_gcode", serialized_substitution(&change));
    config.insert(
        "restore_layer_z_before_toolchange",
        serialized_substitution(
            std::str::from_utf8(&restore_layer_z).expect("writer G-code is UTF-8"),
        ),
    );
    config.insert(
        "deretraction_from_wipe_tower_generator",
        serialized_substitution(
            std::str::from_utf8(&deretraction).expect("writer G-code is UTF-8"),
        ),
    );
    config.insert(
        "layer_num",
        Value::Integer(if result.priming {
            -1
        } else {
            context.layer.index as i64
        }),
    );
    config.insert("layer_z", Value::number(f64::from(result.print_z)));
    config.insert("toolchange_z", Value::number(z));
    let name = "tcr_rotated_gcode";
    let rendered = template::render_for_filament(
        &code,
        &mut config,
        new_tool.unwrap_or(usize::MAX),
        &mut state.template_context,
    )
    .and_then(|text| motion::apply_writer_state(name, &config, &text, state).map(|()| text));
    match rendered {
        Ok(text) => {
            // Config.cpp::unescape_string_cstyle; generated results end in a newline.
            let mut chars = text.chars();
            let mut unescaped = String::with_capacity(text.len());
            while let Some(ch) = chars.next() {
                unescaped.push(if ch == '\\' {
                    match chars.next().expect("tower result ends in newline") {
                        'r' => '\r',
                        'n' => '\n',
                        other => other,
                    }
                } else {
                    ch
                });
            }
            super::sparse_combination::append_height_tag(
                output,
                state,
                settings,
                result.layer_height,
                &unescaped,
            );
            output.extend_from_slice(unescaped.as_bytes());
        }
        Err(error) => {
            state.record_template_failure(name, &error);
            output.extend_from_slice(format!("\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n").as_bytes());
        }
    }
    if let Some(tool) = new_tool {
        pressure_advance::append(output, state, context.traversal, tool);
    }
    let wipe = result
        .wipe_path
        .iter()
        .filter(|_| !will_go_down)
        .map(|&point| transform_wt2_pt(point));
    motion::tower::finish(state, geometry.scale, end, wipe);
    if will_go_down {
        motion::tower::change_z(
            output,
            state,
            current_z,
            "Travel back up to the topmost object layer.",
        );
    }
    if let Some(before) = position_before_toolchange.as_ref() {
        motion::synchronize_toolchange_position(state, before, &output[output_start..]);
    }
    Ok(())
}

// The legacy [name] expansion uses ConfigOptionString::serialize before the motion scan.
fn serialized_substitution(gcode: &str) -> Value {
    let mut escaped = String::with_capacity(gcode.len());
    for ch in gcode.chars() {
        match ch {
            '\r' => escaped.push_str("\\r"),
            '\n' => escaped.push_str("\\n"),
            '\\' | '"' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    Value::String(escaped)
}

fn append_entry_travel(
    change: &mut Vec<u8>,
    state: &mut motion::EmitState,
    start: [f32; 2],
    transform_wt2_pt: impl Fn([f32; 2]) -> [f32; 2],
    input: &Append<'_>,
) -> Result<(), SliceError> {
    let (context, geometry) = (input.context, input.geometry);
    let mut position = [
        state.x as f32,
        state.y as f32,
        state.writer_z.unwrap_or(0.0) as f32,
    ];
    let route_start = if last_position::scan(
        std::str::from_utf8(change).expect("toolchange G-code is UTF-8"),
        &mut position,
    ) {
        let plate_origin = state.xy_offset_f32();
        let origin = [state.origin.0, state.origin.1];
        let offset = [state.extruder_offset.0, state.extruder_offset.1];
        Some(std::array::from_fn(|axis| {
            ((f64::from(position[axis]) + f64::from(plate_origin[axis]) - origin[axis]
                + offset[axis])
                / geometry.scale.factor()) as i64
        }))
    } else {
        state
            .last_position_defined
            .then_some([state.last_scaled_position.0, state.last_scaled_position.1])
    };
    if let Some(route_start) = route_start {
        let destination = motion::tower::object_point_grid(start, state, geometry.scale);
        motion::tower::entry_travel(
            change,
            state,
            [route_start, destination],
            |state| {
                tower_gap::waypoints(
                    state,
                    context,
                    [route_start, destination],
                    transform_wt2_pt,
                    geometry.scale,
                )
            },
            geometry,
        )?;
    }
    Ok(())
}
