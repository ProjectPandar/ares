//! Custom change-filament render lifecycle (`GCode.cpp:7954–7980`).

use super::super::{footprint, motion, placeholders, template, timelapse, value};
use crate::{
    GenerationMetadata, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

pub(in crate::project_slice::gcode_emit::tool_transition) mod dynamic;

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct Context<'a> {
    pub(in crate::project_slice::gcode_emit) traversal: &'a PreparedPostClassicTraversal,
    pub(in crate::project_slice::gcode_emit) tool_ordering:
        Option<&'a super::super::tool_ordering::ToolOrdering>,
    pub(in crate::project_slice::gcode_emit) metadata: GenerationMetadata,
    pub(in crate::project_slice::gcode_emit) first_layer_bounds:
        Option<footprint::FirstLayerBounds>,
    pub(in crate::project_slice::gcode_emit) layer_num: i64,
    pub(in crate::project_slice::gcode_emit) print_z: f64,
    pub(in crate::project_slice::gcode_emit) max_z: f64,
    pub(in crate::project_slice::gcode_emit) temperature_override: Option<i32>,
    pub(in crate::project_slice::gcode_emit) defer_temp_wait: bool,
    pub(in crate::project_slice::gcode_emit) by_object: bool,
}

/// `GCode.cpp:7847`: the mixed-sublayer loop calls `set_extruder` again at
/// the sublayer Z after the ordinary tool pass.
pub(in crate::project_slice::gcode_emit) fn sublayer(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    context: timelapse::Context<'_>,
    print_z: f64,
) -> Result<(), SliceError> {
    super::set_extruder(
        output,
        state,
        filament,
        Context {
            traversal: context.traversal,
            tool_ordering: Some(context.tool_ordering),
            metadata: context.metadata,
            first_layer_bounds: context.first_layer_bounds,
            layer_num: context.layer.index as i64,
            print_z,
            max_z: context.layer.max_z,
            temperature_override: None,
            defer_temp_wait: false,
            by_object: false,
        },
    )
}

/// `GCode.cpp:1377–1379,11240–11242`: publish the outgoing setting as a scalar.
pub(in crate::project_slice::gcode_emit) fn bind_outgoing_nozzle_retraction(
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

pub(super) fn append(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    context: Context<'_>,
) -> Result<String, SliceError> {
    let old = if state.extruder_selected {
        Some(state.extruders.active_id())
    } else {
        state.start_gcode_filament
    };
    state.start_gcode_filament = None;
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
    // `GCode.cpp:11150,11218-11335,11341,11348`: the per-call values are
    // built before the custom retraction, then the parser refresh reads the
    // post-retraction writer (`:5386`), and finally the per-call values win
    // (`:5387`). The outgoing filament is the registered writer Extruder id,
    // not the requested new filament.
    let mut per_call = value::Config::from_shared_base(std::sync::Arc::default(), None);
    dynamic::insert(&mut per_call, state, old, filament, context)?;
    dynamic::insert_retractions(&mut per_call, state, old, filament, context);
    super::temperature::insert_override(&mut per_call, state, filament, context);
    let mut injected = Vec::new();
    motion::retract_for_custom_toolchange(&mut injected, state);
    motion::refresh_writer_state(&mut config, state);
    for (key, value) in per_call.into_shared_map().iter() {
        config.insert(key.clone(), value.clone());
    }
    let runtime = &context.traversal.resolved.views.runtime_gcode;
    injected.extend_from_slice(runtime.change_filament_gcode.0.as_bytes());
    if injected.is_empty() || (runtime.manual_filament_change.0 && state.toolchange_count == 1) {
        return Ok(String::new());
    }
    let source = std::str::from_utf8(&injected).expect("G-code commands and templates are UTF-8");
    let name = "change_filament_gcode";
    let rendered =
        template::render_for_filament(source, &mut config, filament, &mut state.template_context)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                motion::apply_writer_state(name, &config, &text, state).map(|()| text)
            });
    let mut rendered = match rendered {
        Ok(text) => text,
        Err(error) => {
            state.record_template_failure(name, &error);
            format!(
                "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n"
            )
        }
    };
    if !rendered.is_empty() && !rendered.ends_with('\n') {
        rendered.push('\n');
    }
    let gcode = &context.traversal.resolved.views.full.printer.gcode;
    let fan_mover_enabled = gcode.fan_speedup_time.0 != 0.0 || gcode.fan_kickstart.0 > 0.0;
    if fan_mover_enabled {
        output.extend_from_slice(b";_FAN_MOVER_SKIP_START\n");
    }
    output.extend_from_slice(rendered.as_bytes());
    if fan_mover_enabled {
        output.extend_from_slice(b";_FAN_MOVER_SKIP_END\n");
    }
    output.extend_from_slice(b";_FORCE_RESUME_FAN_SPEED\n");
    state.positioned = false;
    if let Some(z) = timelapse::last_motion_z(&rendered) {
        state.writer_z = Some(z);
    }
    Ok(rendered)
}

/// `GCodeProcessor::get_gcode_last_filament` (`2932–2965`): only complete
/// newline-terminated, space-trimmed T lines; retain the last valid ID.
pub(in crate::project_slice::gcode_emit) fn last_start_filament(source: &str) -> Option<usize> {
    source
        .split_inclusive('\n')
        .filter_map(|line| {
            let line = line.strip_suffix('\n')?.trim_matches(' ');
            let id = line.strip_prefix('T')?.parse::<usize>().ok()?;
            (id < 255).then_some(id)
        })
        .next_back()
}

pub(in crate::project_slice::gcode_emit) fn type1_config(
    config: &mut value::Config,
    state: &motion::EmitState,
    (old, filament): (Option<usize>, usize),
    context: timelapse::Context<'_>,
    print_z: f32,
) -> Result<(), SliceError> {
    dynamic::insert(
        config,
        state,
        old,
        filament,
        Context {
            traversal: context.traversal,
            tool_ordering: Some(context.tool_ordering),
            metadata: context.metadata,
            first_layer_bounds: context.first_layer_bounds,
            layer_num: context.layer.index as i64,
            print_z: f64::from(print_z),
            max_z: context.layer.max_z,
            temperature_override: None,
            defer_temp_wait: false,
            by_object: false,
        },
    )?;
    config.insert(
        "toolchange_count",
        value::Value::Integer((state.toolchange_count + 1) as i64),
    );
    Ok(())
}
