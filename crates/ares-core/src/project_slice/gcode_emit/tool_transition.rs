//! Filament template lifecycle from `GCode::set_extruder` (7759–7777,8018–8043).

use super::{motion, placeholders, template, timelapse, value};
use crate::SliceError;

mod change;
pub(super) mod temperature;
pub(super) use change::{Context, last_start_filament, type1_config};

pub(super) fn initial(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    metadata: crate::GenerationMetadata,
    first_layer_bounds: Option<super::footprint::FirstLayerBounds>,
) -> Result<(), SliceError> {
    set_extruder(
        output,
        state,
        state.initial_filaments.initial(),
        change::Context {
            traversal,
            tool_ordering: None,
            metadata,
            first_layer_bounds,
            layer_num: -1,
            print_z: 0.0,
            max_z: 0.0,
            temperature_override: None,
            defer_temp_wait: false,
            by_object: false,
        },
    )
}

/// `GCode.cpp:7512–7530,7542–7560`: the caller has an eligible tower event
/// or a real non-tower change.
pub(super) fn before_change(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    context: timelapse::Context<'_>,
    tower: bool,
) -> Result<(), SliceError> {
    let photo = &state.farthest_point;
    if !state.traditional_timelapse
        || state.has_insert_timelapse_gcode
        || (photo.enabled && photo.farthest_is_photo_head)
    {
        return Ok(());
    }
    let dual_nozzle = context
        .traversal
        .resolved
        .views
        .full
        .project
        .print
        .nozzle_diameter
        .0
        .len()
        == 2;
    let current_is_photo_head =
        state.extruder_selected && state.print_wide_head() == state.most_used_extruder;
    let is_case_b = photo.enabled && !photo.farthest_is_photo_head;
    let should_insert = if dual_nozzle {
        current_is_photo_head != is_case_b
    } else {
        tower
    };
    if !should_insert || (!tower && !state.extruder_selected) {
        return Ok(());
    }
    motion::prepare_traditional_timelapse(output, state);
    motion::append_object_start(output, state);
    timelapse::append_and_track(output, state, context)?;
    state.has_insert_timelapse_gcode = true;
    Ok(())
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    context: timelapse::Context<'_>,
) -> Result<(), SliceError> {
    set_extruder(
        output,
        state,
        filament,
        change::Context {
            traversal: context.traversal,
            tool_ordering: Some(context.tool_ordering),
            metadata: context.metadata,
            first_layer_bounds: context.first_layer_bounds,
            layer_num: context.layer.index as i64,
            print_z: context.layer.z,
            max_z: context.layer.max_z,
            temperature_override: None,
            defer_temp_wait: false,
            by_object: false,
        },
    )
}

pub(super) struct TowerChange {
    pub(super) filament: usize,
    pub(super) print_z: f64,
    pub(super) priming: bool,
    pub(super) temperature_override: Option<i32>,
}

/// `append_tcr2` invokes `set_extruder` at the result's Z, including priming.
pub(super) fn tower(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    context: timelapse::Context<'_>,
    change: TowerChange,
) -> Result<(), SliceError> {
    set_extruder(
        output,
        state,
        change.filament,
        change::Context {
            traversal: context.traversal,
            tool_ordering: Some(context.tool_ordering),
            metadata: context.metadata,
            first_layer_bounds: context.first_layer_bounds,
            layer_num: if change.priming {
                -1
            } else {
                context.layer.index as i64
            },
            print_z: change.print_z,
            max_z: context.layer.max_z,
            temperature_override: change.temperature_override,
            defer_temp_wait: super::wipe_tower::wait_for_temp_enabled(
                &context.traversal.resolved.views.full,
            ),
            by_object: false,
        },
    )
}

/// `GCode.cpp:1377–1379,11240–11242`: publish the outgoing setting as a scalar.
pub(super) fn bind_outgoing_nozzle_retraction(
    config: &mut value::Config,
    lengths: &[crate::Nullable<crate::OrcaFloat>],
    old: Option<usize>,
) {
    let length = old.map_or(0.0, |id| match lengths.get(id).unwrap_or(&lengths[0]) {
        crate::Nullable::Value(value) => f64::from(value.0 as f32),
        crate::Nullable::Nil => f64::NAN,
    });
    config.insert("filament_retract_length_nc", value::Value::number(length));
}

pub(super) fn set_extruder(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    context: Context<'_>,
) -> Result<(), SliceError> {
    let position_before_toolchange = motion::capture_toolchange_position(state);
    let output_start = output.len();
    if !state.extruders.multiple() {
        let is_bbl = context.traversal.resolved.is_bbl;
        let layer_id = i32::try_from(state.layer_chunk_index).unwrap_or(i32::MAX);
        state.current_hotend = state.placeholder_hotend_id(is_bbl, filament, layer_id);
        state.current_nozzle_id = state.placeholder_nozzle_id(filament, layer_id);
        state.bbl_init_pending = false;
        append_filament(
            output,
            state,
            filament,
            FilamentTemplate::Start { close_mask: false },
            context,
        )?;
        super::pressure_advance::append_selection(output, state, context.traversal, filament);
        motion::tool_selection::toolchange(output, state, context.traversal, filament, "");
        motion::tool_selection::sync_active_extruder_config(state, context.traversal);
        if let Some(before) = position_before_toolchange.as_ref() {
            motion::synchronize_toolchange_position(state, before, &output[output_start..]);
        }
        return Ok(());
    }
    state.toolchange_count += 1;
    motion::retract_for_toolchange(output, state, !context.by_object);
    if context.by_object {
        // GCode.cpp:11067–11069: flush the object change before the filament end template.
        motion::append_object_start(output, state);
    }
    let close_mask = if state.extruder_selected {
        let outgoing = state.extruders.active_id();
        let inserted = append_filament(output, state, outgoing, FilamentTemplate::End, context)?;
        let printer = &context.traversal.resolved.views.full.printer.gcode;
        let map = &printer.physical_extruder_map.0;
        // GCode.cpp:11107–11117: unmapped filaments cannot share a heater here.
        let same_physical_extruder = printer.is_imex.0
            && !map.is_empty()
            && outgoing < map.len()
            && filament < map.len()
            && map[outgoing].0 == map[filament].0;
        if !same_physical_extruder {
            temperature::pre(output, state, context);
        }
        inserted
    } else {
        false
    };
    temperature::preheat_for_tower(output, state, filament, context);
    let custom = change::append(output, state, filament, context)?;
    motion::tool_selection::toolchange(output, state, context.traversal, filament, &custom);
    motion::tool_selection::sync_active_extruder_config(state, context.traversal);
    state.bbl_init_pending = false;
    // `GCode.cpp:11399-11405` (`set_extruder` tail): SEMM without a prime
    // tower re-emits the nozzle temperature after every filament change —
    // initial-layer while `m_layer_index <= 0`, ordinary after.
    if state.options.single_extruder_multi_material
        && !context
            .traversal
            .resolved
            .views
            .full
            .process
            .print
            .enable_prime_tower
            .0
    {
        let filament_settings = &context.traversal.resolved.views.full.filament.print;
        // `m_layer_index` is global across objects, so a later object's
        // first layer takes the ordinary value; `layer_chunk_index` is
        // that counter, unlike the per-object `layer_index`.
        let (key, values) = if state.layer_chunk_index == 0 {
            (
                "nozzle_temperature_initial_layer",
                &filament_settings.nozzle_temperature_initial_layer,
            )
        } else {
            ("nozzle_temperature", &filament_settings.nozzle_temperature)
        };
        let new_fi = motion::tool_selection::active_filament_config_index(
            state,
            context.traversal,
            filament,
        );
        let temperature = crate::options::vector_at::int_def(&values.0, new_fi, key);
        super::temperature::append(
            output,
            context.traversal.resolved.views.runtime_gcode.gcode_flavor,
            temperature as u32,
            false,
            None,
        );
    }
    append_filament(
        output,
        state,
        filament,
        FilamentTemplate::Start { close_mask },
        context,
    )?;
    temperature::post(output, state, context);
    super::pressure_advance::append_selection(output, state, context.traversal, filament);
    state.last_position_defined = false;
    if let Some(before) = position_before_toolchange.as_ref() {
        motion::synchronize_toolchange_position(state, before, &output[output_start..]);
    }
    Ok(())
}

enum FilamentTemplate {
    End,
    Start { close_mask: bool },
}

fn append_filament(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    invocation: FilamentTemplate,
    context: change::Context<'_>,
) -> Result<bool, SliceError> {
    let start = matches!(invocation, FilamentTemplate::Start { .. });
    let runtime = &context.traversal.resolved.views.runtime_gcode;
    let (name, sources) = if start {
        ("filament_start_gcode", &runtime.filament_start_gcode.0)
    } else {
        ("filament_end_gcode", &runtime.filament_end_gcode.0)
    };
    let source = crate::options::vector_at::str_or(sources, filament, "");
    if source.is_empty() {
        return Ok(false);
    }
    // GCode.cpp:7775-7779 consumes the mask only at an old end invocation.
    let inserted_mask = if !start && let Some(code) = state.filament_instances_code.take() {
        output.extend_from_slice(b"M624 ");
        output.extend_from_slice(&code);
        output.push(b'\n');
        true
    } else {
        false
    };
    let layer_count = state.total_layer_count;
    let writer_temperatures = state.writer_temperatures;
    let non_support = state.initial_filaments.non_support();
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
            layer_count,
            writer_temperatures,
            non_support,
            state.filament_map_layers,
        ),
    )?;
    motion::refresh_writer_state(&mut config, state);
    if start {
        let fi = motion::tool_selection::active_filament_config_index(
            state,
            context.traversal,
            filament,
        );
        placeholders::refresh_filament_aliases(&mut config, filament, fi);
        // GCode.cpp:11409-11414 updates hotend, logical filament, and physical ids.
        let layer_id = i32::try_from(state.layer_chunk_index).unwrap_or(i32::MAX);
        for (key, value) in [
            ("current_extruder", filament as i64),
            ("current_hotend", i64::from(state.current_hotend)),
            ("current_filament_id", filament as i64),
            (
                "current_extruder_id",
                state.initial_filaments.extruder_id(filament),
            ),
            (
                "current_nozzle_id",
                state.placeholder_nozzle_id(filament, layer_id),
            ),
        ] {
            config.insert(key, value::Value::Integer(value));
        }
        temperature::insert_override(&mut config, state, filament, context);
    }
    config.insert("layer_num", value::Value::Integer(context.layer_num));
    config.insert(
        "layer_z",
        value::Value::number(state.writer_z.unwrap_or(0.0) - state.options.z_offset),
    );
    config.insert("max_layer_z", value::Value::number(context.max_z));
    let template_filament = if start {
        filament as i64
    } else {
        // End-template uses old physical extruder ID; start uses logical (`GCode.cpp:7770,8027`).
        let map = &context
            .traversal
            .resolved
            .views
            .full
            .project
            .gcode
            .filament_map
            .0;
        map.get(filament).map_or(0, |value| i64::from(value.0 - 1))
    };
    config.insert(
        "filament_extruder_id",
        value::Value::Integer(template_filament),
    );
    let rendered = match template::render_for_filament(
        source,
        &mut config,
        filament,
        &mut state.template_context,
    ) {
        Ok(rendered) => {
            motion::apply_writer_state(name, &config, &rendered, state).map(|()| rendered)
        }
        Err(error) => {
            let error = error.to_string();
            state.record_template_failure(name, &error);
            Err(error)
        }
    };
    match rendered {
        Ok(rendered) => {
            output.extend_from_slice(rendered.as_bytes());
            if !rendered.is_empty() && !rendered.ends_with('\n') {
                output.push(b'\n');
            }
        }
        Err(error) => output.extend_from_slice(
            format!("\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n").as_bytes(),
        ),
    }
    if let FilamentTemplate::Start { close_mask: true } = invocation {
        output.extend_from_slice(b"M625\n");
    }
    Ok(inserted_mask)
}
