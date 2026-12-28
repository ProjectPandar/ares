//! Per-layer emission helpers split from the emit driver: fan allowance,
//! print preamble, and the layer-change G-code templates.

use crate::{GenerationMetadata, project_slice::extruders};

use super::super::gcode_emit::{SliceError, template, value};
use super::PreparedPostClassicTraversal;

pub(super) struct LayerChangeTemplate {
    max_additional_fan: f64,
    metadata: GenerationMetadata,
    first_layer_bounds: Option<super::footprint::FirstLayerBounds>,
}

impl LayerChangeTemplate {
    pub(super) fn new(
        traversal: &PreparedPostClassicTraversal,
        metadata: GenerationMetadata,
        first_layer_bounds: Option<super::footprint::FirstLayerBounds>,
    ) -> Self {
        Self {
            max_additional_fan: max_additional_fan(traversal),
            metadata,
            first_layer_bounds,
        }
    }
}

fn max_additional_fan(traversal: &PreparedPostClassicTraversal) -> f64 {
    let used = extruders::collect_project_object_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        traversal.resolved.logical_filament_count,
    );
    let speeds = &traversal
        .resolved
        .views
        .full
        .filament
        .print
        .additional_cooling_fan_speed
        .0;
    used.into_iter()
        .flatten()
        .filter_map(|extruder| speeds.get(extruder).or_else(|| speeds.first()))
        .map(|speed| speed.0)
        .max()
        .map_or(0.0, f64::from)
}
mod startup;
pub(super) use startup::append_print_preamble;

pub(super) struct LayerTemplateContext<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) layer_index: usize,
    pub(super) layer_z: f64,
    /// `m_max_layer_z` (`GCode.cpp:4638`): running max of the OFFSET
    /// writer z (`print_z + z_offset`) — layers ascend, so this equals
    /// the current layer's offset z.
    pub(super) max_layer_z: f64,
    pub(super) context: &'a LayerChangeTemplate,
}

/// Renders `before_layer_change_gcode` with `layer_num`, `layer_z`, and
/// `max_layer_z` in scope (`GCode.cpp:4631-4641`).
pub(super) fn append_before_layer_change_gcode(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    template_context: LayerTemplateContext<'_>,
) -> Result<(), SliceError> {
    let LayerTemplateContext {
        traversal,
        layer_index,
        layer_z,
        max_layer_z,
        context,
    } = template_context;
    let template = traversal
        .resolved
        .views
        .runtime_gcode
        .before_layer_change_gcode
        .0
        .as_str();
    if template.is_empty() {
        return Ok(());
    }
    if template.trim().is_empty() {
        output.push(b'\n');
        return Ok(());
    }
    let mut config = super::placeholders::base_config(
        traversal,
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
            state.filament_map_layers,
        ),
    )?;
    // `ppi.update_from_gcodewriter(m_writer)` refreshes `position`/
    // E-counters before each template (`GCode.cpp:3896`).
    super::motion::refresh_writer_state(&mut config, state);
    config.insert("layer_num", value::Value::Integer(layer_index as i64));
    config.insert("layer_z", value::Value::number(layer_z));
    config.insert("max_layer_z", value::Value::number(max_layer_z));
    // Render or write-back failure both reduce to the inline report —
    // the processed text is discarded (`GCode.cpp:3920-3933` returns the
    // block instead of the template output; `slic3r_errors` via
    // `record_template_failure` abort the export at the end).
    let name = "before_layer_change_gcode";
    let mut failure_error = String::new();
    // GCode.cpp:4639-4641 renders with the current logical writer filament.
    let rendered = match template::render_for_filament(
        template,
        &mut config,
        state.extruders.active_id(),
        &mut state.template_context,
    ) {
        Ok(rendered) => Some(rendered),
        Err(error) => {
            failure_error = error.to_string();
            state.record_template_failure(name, &failure_error);
            None
        }
    };
    let failed = rendered.as_deref().is_none_or(|text| {
        super::motion::apply_writer_state(name, &config, text, state)
            .map_err(|error| failure_error = error)
            .is_err()
    });
    if failed {
        let error = failure_error;
        output.extend_from_slice(
            format!(
                "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n\n"
            )
            .as_bytes(),
        );
        return Ok(());
    }
    output.extend_from_slice(rendered.unwrap().as_bytes());
    output.push(b'\n');
    Ok(())
}

pub(super) fn append_layer_change(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    template_context: LayerTemplateContext<'_>,
    (mark_fan_change, has_wipe_tower): (bool, bool),
) -> Result<(), SliceError> {
    let LayerTemplateContext {
        traversal,
        layer_index,
        layer_z,
        max_layer_z,
        context,
    } = template_context;
    let template = &traversal.resolved.views.runtime_gcode.layer_change_gcode.0;
    if !template.is_empty() {
        let mut config = super::placeholders::base_config(
            traversal,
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
                state.filament_map_layers,
            ),
        )?;
        super::motion::refresh_writer_state(&mut config, state);
        insert_layer_mass(&mut config, state, traversal, has_wipe_tower);
        // `GCode.cpp:6113-6119`: the writer's current filament and its nozzle.
        let current = state.extruders.active_id();
        config.insert("current_filament_id", value::Value::Integer(current as i64));
        let layer_id = i32::try_from(layer_index).unwrap_or(i32::MAX);
        config.insert(
            "current_nozzle_id",
            value::Value::Integer(state.placeholder_nozzle_id(current, layer_id)),
        );
        config.insert("layer_num", value::Value::Integer(layer_index as i64));
        config.insert("layer_z", value::Value::number(layer_z));
        config.insert("max_layer_z", value::Value::number(max_layer_z));
        config.insert(
            "max_additional_fan",
            value::Value::number(context.max_additional_fan),
        );
        // `GCode.cpp:4679`: `most_used_physical_extruder_id` =
        // `physical_extruder_map.get_at(most_used_extruder)` — the layer's
        // most-used logical extruder mapped to its physical extruder
        // (`ToolOrdering.cpp:955-976` counts; `state.most_used_extruder`).
        let physical_extruder_map = &traversal
            .resolved
            .views
            .runtime_gcode
            .physical_extruder_map
            .0;
        let most_used_physical_extruder_id = physical_extruder_map
            .get(state.most_used_extruder)
            .or_else(|| physical_extruder_map.first())
            .map_or(0, |value| value.0);
        config.insert(
            "most_used_physical_extruder_id",
            value::Value::Integer(most_used_physical_extruder_id as i64),
        );
        // Render or write-back failure both produce only the inline
        // report (`GCode.cpp:3920-3933`).
        let mut failure_error = String::new();
        // GCode.cpp:4682-4684 keeps the current logical writer filament.
        let rendered = match template::render_for_filament(
            template,
            &mut config,
            state.extruders.active_id(),
            &mut state.template_context,
        ) {
            Ok(rendered) => Some(rendered),
            Err(error) => {
                failure_error = error.to_string();
                state.record_template_failure("layer_change_gcode", &failure_error);
                None
            }
        };
        let name = "layer_change_gcode";
        let failed = rendered.as_deref().is_none_or(|text| {
            super::motion::apply_writer_state(name, &config, text, state)
                .map_err(|error| failure_error = error)
                .is_err()
        });
        if failed {
            let error = failure_error;
            output.extend_from_slice(
                format!(
                    "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n\n"
                )
                .as_bytes(),
            );
        } else {
            output.extend_from_slice(rendered.unwrap().as_bytes());
            output.push(b'\n');
        }
    }
    if mark_fan_change {
        output.extend_from_slice(b";_SET_FAN_SPEED_CHANGING_LAYER\n");
    }
    Ok(())
}

/// `GCode::process_layer_change_gcode` and `mass_load_limited_machine_acceleration`.
fn insert_layer_mass(
    config: &mut value::Config,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    has_wipe_tower: bool,
) {
    const EPSILON: f64 = 1e-4;
    let tower = state.wipe_tower.as_ref().filter(|_| has_wipe_tower);
    let mut accumulated = 0.0;
    for &id in state.extruders.ids() {
        let (volume, density) = state.extruders.volume_and_density(
            id,
            &state.extruder,
            (state.options.filament_area, state.options.filament_density),
            state.options.single_extruder_multi_material,
        );
        let tower_volume = tower.map_or(0.0, |tower| {
            f64::from(tower.used_filament(id) as f32 * 2.4052_f32)
        });
        let weight = (volume + tower_volume) * density * 0.001;
        if weight > 0.0 {
            accumulated += weight;
        }
    }
    let machine = &traversal.resolved.views.full.printer.machine;
    let limit = machine
        .machine_max_acceleration_y
        .0
        .iter()
        .fold(1e10_f64, |limit, value| limit.min(value.0));
    let force = machine.machine_max_force_y.0;
    let bed_mass = machine.machine_bed_mass_y.0;
    let limit = if force > EPSILON && bed_mass > EPSILON && accumulated > EPSILON {
        limit.min(force * 1e6 / (bed_mass + accumulated))
    } else {
        limit
    };
    let previous =
        accumulated - std::mem::replace(&mut state.last_layer_accumulated_mass, accumulated);
    let previous = if previous <= EPSILON { 0.0 } else { previous };

    config.insert("curr_y_acceleration_limit", value::Value::number(limit));
    config.insert("curr_accumulated_mass", value::Value::number(accumulated));
    config.insert("previous_layer_mass", value::Value::number(previous));
    config.insert("curr_layer_mass", value::Value::number(previous));
}
