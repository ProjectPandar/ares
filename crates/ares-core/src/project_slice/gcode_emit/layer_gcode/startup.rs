//! Ordinary initial writer selection and filament-start (`GCode.cpp:3144,3227,7710`).

use super::super::{motion, tags, template};
use crate::{
    GenerationMetadata, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

pub(in crate::project_slice::gcode_emit) fn append_print_preamble(
    output: &mut Vec<u8>,
    state: &mut super::super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    metadata: GenerationMetadata,
    first_layer_bounds: Option<super::super::footprint::FirstLayerBounds>,
) -> Result<(), SliceError> {
    let is_bbl = tags::Tags::of(traversal).is_bbl();
    let multiple_extruders = state.extruders.multiple();
    let initial = state.initial_filaments.initial();
    let filament = if is_bbl {
        state.initial_filaments.non_support()
    } else {
        initial
    };
    if !is_bbl && multiple_extruders {
        super::super::tool_transition::initial(
            output,
            state,
            traversal,
            metadata,
            first_layer_bounds,
        )?;
        super::super::pressure_advance::append_secondary_heads(output, state, traversal, initial);
        return Ok(());
    }
    // BBL's `init_extruder` already selected the initial extruder
    // BEFORE its filament-start render (`GCode.cpp:3144-3148`); the
    // non-BBL `set_extruder` now writes the tool command and selects
    // the extruder before rendering too (`GCode.cpp:11029-11077 (v2.5.5)`).
    if is_bbl {
        super::super::motion::tool_selection::select(state, traversal, filament);
        state.current_hotend = state.initial_filaments.initial_hotend();
        state.current_nozzle_id = state.initial_filaments.initial_nozzle_id();
        state.bbl_init_pending = true;
    } else {
        let emitted = super::super::motion::tool_selection::toolchange(
            output, state, traversal, filament, "",
        );
        super::super::motion::tool_selection::sync_active_extruder_config(state, traversal);
        if emitted {
            super::super::tool_transition::append_semm_temperature(
                output, state, traversal, filament,
            );
        }
    }
    // BBL renders this explicitly before `;VT` (`GCode.cpp:3143-3154`);
    // compatible printers render it from the initial set_extruder call
    // (`GCode.cpp:7710-7745`).
    if let Some(source) = traversal
        .resolved
        .views
        .runtime_gcode
        .filament_start_gcode
        .0
        .get(filament)
        .or_else(|| {
            traversal
                .resolved
                .views
                .runtime_gcode
                .filament_start_gcode
                .0
                .first()
        })
        // `GCode.cpp:7710-7745` processes this through PlaceholderParser;
        // its skipper (`PlaceholderParser.cpp:2510-2520`) reduces Orca's
        // whitespace-only default sentinel to no output and no newline.
        .filter(|source| !source.trim().is_empty())
    {
        // Machine-start's `position` assignment was already written back
        // into writer state by the caller (`gcode_emit.rs`), so the
        // refresh below seeds upstream's post-assignment `m_pos`.
        let mut config = super::super::placeholders::base_config(
            traversal,
            metadata,
            (
                first_layer_bounds,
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
        super::super::motion::refresh_writer_state(&mut config, state);
        if !is_bbl {
            config.insert(
                "current_extruder",
                super::super::value::Value::Integer(filament as i64),
            );
        }
        config.insert(
            "filament_extruder_id",
            super::super::value::Value::Integer(filament as i64),
        );
        // GCode.cpp:4423-4424,11003-11004: the non-BBL extruder is
        // selected only inside set_extruder after this render
        // (GCode.cpp:7736-7746), so the rendered filament's ids are
        // bound here rather than read from the active filament.
        config.insert(
            "current_filament_id",
            super::super::value::Value::Integer(filament as i64),
        );
        config.insert(
            "current_extruder_id",
            super::super::value::Value::Integer(state.initial_filaments.extruder_id(filament)),
        );
        config.insert(
            "current_nozzle_id",
            super::super::value::Value::Integer(state.placeholder_first_nozzle_id(filament)),
        );
        // Before the first change_layer, m_layer_index is -1
        // (`GCode.hpp:193`). The BBL startup dyn config overlays all
        // three layer keys (`GCode.cpp:4428-4430`): the writer-domain
        // Z minus z_offset and the running m_max_layer_z.
        config.insert("layer_num", super::super::value::Value::Integer(-1));
        config.insert(
            "layer_z",
            super::super::value::Value::number(
                state.writer_z.unwrap_or(0.0) - state.options.z_offset,
            ),
        );
        config.insert(
            "max_layer_z",
            super::super::value::Value::number(f64::from(state.max_layer_z)),
        );
        let name = "filament_start_gcode";
        // Render and write-back failures both emit only the inline
        // report (`GCode.cpp:3920-3933`).
        let mut failure_error = String::new();
        let failed = match template::render(source, &mut config, &mut state.template_context) {
            Err(error) => {
                failure_error = error.to_string();
                state.record_template_failure(name, &failure_error);
                true
            }
            Ok(rendered) => match motion::apply_writer_state(name, &config, &rendered, state) {
                Ok(()) => {
                    output.extend_from_slice(rendered.as_bytes());
                    if !rendered.ends_with('\n') {
                        output.push(b'\n');
                    }
                    false
                }
                Err(error) => {
                    failure_error = error;
                    true
                }
            },
        };
        if failed {
            let error = failure_error;
            output.extend_from_slice(
                format!(
                    "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n\n"
                )
                .as_bytes(),
            );
        }
    }
    // `set_extruder` finishes selecting the extruder once
    // filament-start rendered (`GCode.cpp:7746`): later template
    // write-backs (layer/before/after) apply the extruder offset.
    if !is_bbl {
        super::super::pressure_advance::append_selection(output, state, traversal, filament);
    }
    if is_bbl {
        let multiple_nozzles = super::super::tool_ordering::nozzle_count(traversal)
            .into_iter()
            .any(|count| count > 1);
        if multiple_nozzles {
            let nozzle = state
                .layered_group
                .as_ref()
                .filter(|group| group.is_dynamic())
                .and_then(|group| group.first_nozzle_for_filament(initial))
                .map_or(-1, |nozzle| nozzle.group_id as i64);
            output.extend_from_slice(format!(";VT{initial} H{nozzle}\n").as_bytes());
        } else {
            output.extend_from_slice(format!(";VT{initial}\n").as_bytes());
        }
    }
    if is_bbl {
        super::super::pressure_advance::append(output, state, traversal, filament);
        super::super::machine::append_start_temperature_wait(output, traversal, state);
        super::super::machine::append_exhaust_and_preamble(output, traversal, state);
        // `GCode.cpp:4516-4520`: after the preamble the writer is
        // re-selected onto the initial filament before the detector
        // open, unless a Type2 priming tower controls the initial
        // selection. `set_extruder` emits nothing when the writer
        // already sits on the initial filament
        // (`GCodeWriter.cpp:1678`).
        let type2_tower = state
            .wipe_tower
            .as_ref()
            .is_some_and(|tower| !tower.is_type1());
        let priming = traversal
            .resolved
            .views
            .full
            .process
            .gcode
            .single_extruder_multi_material_priming
            .0;
        let need_change = !state.extruder_selected || state.extruders.active_id() != initial;
        if !(type2_tower && priming) && need_change {
            super::super::tool_transition::initial(
                output,
                state,
                traversal,
                metadata,
                first_layer_bounds,
            )?;
        }
        if super::super::calibration::mode(traversal) != crate::CalibMode::PaLine {
            output.extend_from_slice(b"M981 S1 P20000 ;open spaghetti detector\n");
        }
    }
    super::super::pressure_advance::append_secondary_heads(output, state, traversal, initial);
    Ok(())
}
