use crate::{
    GenerationMetadata, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::{close_fan::close_fan_layers, footprint, motion, template, tool_ordering::LayerTools};

mod envelope;
mod exhaust_fan;
pub(super) mod first_filaments;
mod start_config;
mod temperature;

#[derive(Clone, Copy)]
pub(super) struct WriterTemperatures {
    pub(super) minimum_vitrification: i32,
    pub(super) overall_chamber: i32,
}

impl Default for WriterTemperatures {
    fn default() -> Self {
        Self {
            minimum_vitrification: i32::MAX,
            overall_chamber: 0,
        }
    }
}

impl WriterTemperatures {
    /// The shared integer bindings set in `GCode.cpp:4001–4013,4031–4034`.
    pub(super) fn new(traversal: &PreparedPostClassicTraversal, writer_ids: &[usize]) -> Self {
        let vitrification = &traversal
            .resolved
            .views
            .full
            .filament
            .gcode
            .temperature_vitrification;
        let mut temperatures = Self::default();
        for &id in writer_ids {
            temperatures.minimum_vitrification =
                temperatures
                    .minimum_vitrification
                    .min(temperature::filament_int(
                        vitrification,
                        id,
                        "temperature_vitrification",
                    ));
        }
        temperatures.overall_chamber =
            temperature::overall_chamber_temperature(traversal, writer_ids);
        temperatures
    }
}

/// The first-layer nozzle temperature of one filament
/// (`_print_first_layer_extruder_temperatures`, `GCode.cpp:3338`).
pub(in crate::project_slice::gcode_emit) fn initial_layer_nozzle_temperature(
    settings: &crate::ProjectSettings,
    tool: usize,
) -> i32 {
    temperature::filament_int(
        &settings.filament.print.nozzle_temperature_initial_layer,
        tool,
        "nozzle_temperature_initial_layer",
    )
}

/// The first-layer bed temperature
/// (`_print_first_layer_bed_temperature`, `GCode.cpp:3337`).
pub(in crate::project_slice::gcode_emit) fn first_layer_bed_temperature(
    traversal: &PreparedPostClassicTraversal,
    first_printing_filament: usize,
    first_layer_tools: &[usize],
) -> i32 {
    temperature::first_layer_bed_temperature(traversal, first_printing_filament, first_layer_tools)
}

/// The first-line M73 placeholder consumed by the G-code processor
/// (`GCode.cpp:4369`).
pub(super) fn append_first_line_m73(output: &mut Vec<u8>) {
    output.extend_from_slice(super::processor::FIRST_M73_TAG.as_bytes());
    output.push(b'\n');
}

pub(super) fn append_limits(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    initial_extruder_id: usize,
    used_filaments: &[usize],
) -> Result<(), SliceError> {
    let flavor = traversal.resolved.views.full.printer.gcode.gcode_flavor;
    // `print_machine_envelope` runs for Marlin-family flavors only, after the
    // machine start G-code (`GCode.cpp:3939-3944`).
    if matches!(
        flavor,
        crate::GCodeFlavor::MarlinLegacy
            | crate::GCodeFlavor::MarlinFirmware
            | crate::GCodeFlavor::RepRapFirmware
    ) && traversal
        .resolved
        .views
        .full
        .printer
        .machine
        .emit_machine_limits_to_gcode
        .0
    {
        envelope::append_machine_envelope(output, traversal, used_filaments)?;
    }
    // Disable fan for printers with an auxiliary fan
    // (`GCode.cpp:2822-2826`, `Config.hpp:624-627`: get_at(initial_extruder_id);
    // an empty vector uses the registered default `1`).
    let settings = &traversal.resolved.views.full;
    let close_fan = &settings.filament.print.close_fan_the_first_x_layers.0;
    if settings.printer.gcode.auxiliary_fan.0
        && close_fan_layers(close_fan, initial_extruder_id) != 0
    {
        let comments = settings.process.print.gcode_comments.0;
        let fan_comment = if comments { " ; disable fan" } else { "" };
        let aux_comment = if comments {
            " ; disable additional fan "
        } else {
            ""
        };
        output.extend_from_slice(
            format!("M106 S0{fan_comment}\nM106 P2 S0{aux_comment}\n").as_bytes(),
        );
    }
    Ok(())
}

/// Nozzle and bed temperature transition from `GCode.cpp:6906–6971`.
pub(super) fn append_second_layer_transition(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &motion::EmitState,
    bed_cache: &mut i32,
    layer_tools: &LayerTools,
) {
    let settings = &traversal.resolved.views.full;
    let mode = state.template_context.imex_mode();
    if mode.is_parallel() {
        temperature::append_imex_layer_two(
            output,
            traversal,
            state,
            layer_tools.extruders.first().copied(),
        );
    } else {
        append_ordinary_layer_two(output, traversal, state);
    }
    use crate::ProjectBedType;
    let filament = &settings.filament.print;
    let temps: &[crate::OrcaInts] = match settings.project.print.curr_bed_type {
        ProjectBedType::DefaultPlate => &[],
        ProjectBedType::SupertackPlate => std::slice::from_ref(&filament.supertack_plate_temp),
        ProjectBedType::CoolPlate => std::slice::from_ref(&filament.cool_plate_temp),
        ProjectBedType::EngineeringPlate => std::slice::from_ref(&filament.eng_plate_temp),
        ProjectBedType::HighTempPlate => std::slice::from_ref(&filament.hot_plate_temp),
        ProjectBedType::TexturedPeiPlate => std::slice::from_ref(&filament.textured_plate_temp),
        ProjectBedType::TexturedCoolPlate => {
            std::slice::from_ref(&filament.textured_cool_plate_temp)
        }
    };
    let temps: Vec<i32> = temps
        .iter()
        .flat_map(|values| values.0.iter().map(|value| value.0))
        .collect();
    // GCode.cpp:5532-5541,6958-6964: ordinary temperatures still use the
    // first-layer-used filament set, not the entire configured palette.
    let bed_temp = match settings.printer.gcode.bed_temperature_formula {
        // GCode.cpp:6650,6963: the filament that starts this layer.
        crate::BedTemperatureFormula::FirstFilament => layer_tools
            .extruders
            .first()
            .and_then(|&tool| temps.get(tool))
            .or_else(|| temps.first())
            .copied()
            .unwrap_or_else(|| {
                temperature::bed_temperature_default(settings.project.print.curr_bed_type, false)
            }),
        crate::BedTemperatureFormula::HighestTemp if temps.is_empty() => {
            temperature::bed_temperature_default(settings.project.print.curr_bed_type, false)
        }
        crate::BedTemperatureFormula::HighestTemp => state
            .initial_filaments
            .first_layer_tools()
            .iter()
            .filter_map(|&tool| temps.get(tool).or_else(|| temps.first()))
            .copied()
            .fold(0, i32::max),
    };
    // `GCodeWriter::set_bed_temperature` (`GCodeWriter.cpp:168-175`)
    // refreshes the writer cache on every changed value, so the next
    // sequential-object transition compares against the live value.
    if bed_temp != *bed_cache {
        output.extend_from_slice(format!("M140 S{bed_temp} ; set bed temperature\n").as_bytes());
        *bed_cache = bed_temp;
    }
}

fn append_ordinary_layer_two(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &motion::EmitState,
) {
    let settings = &traversal.resolved.views.full;
    let single_extruder_multi_material = traversal
        .resolved
        .views
        .runtime_gcode
        .single_extruder_multi_material
        .0;
    let multiple_extruders = state.extruders.multiple() && !single_extruder_multi_material;
    let ooze_prevention = settings.process.print.ooze_prevention.0;
    for &tool in state.extruders.ids() {
        if (single_extruder_multi_material || ooze_prevention)
            && tool != state.extruders.active_id()
        {
            continue;
        }
        let fi = motion::tool_selection::active_filament_config_index(state, traversal, tool);
        let temperature = temperature::filament_int(
            &settings.filament.print.nozzle_temperature,
            fi,
            "nozzle_temperature",
        );
        let initial = temperature::filament_int(
            &settings.filament.print.nozzle_temperature_initial_layer,
            fi,
            "nozzle_temperature_initial_layer",
        );
        if temperature > 0 && temperature != initial {
            super::temperature::append_logical(
                output,
                &settings.printer.gcode,
                temperature as u32,
                false,
                multiple_extruders.then_some(tool),
            );
        }
    }
}

pub(super) fn render_start_template(
    (name, source): (&str, &str),
    state: &mut motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    metadata: GenerationMetadata,
    first_layer_bounds: Option<footprint::FirstLayerBounds>,
) -> Result<String, SliceError> {
    if source.is_empty() {
        return Ok(String::new());
    }
    let mut config =
        start_config::self_start_config(traversal, state, metadata, first_layer_bounds)?;
    let result = template::render_for_filament(
        source,
        &mut config,
        state.initial_filaments.initial(),
        &mut state.template_context,
    )
    .and_then(|rendered| {
        motion::apply_writer_state(name, &config, &rendered, state).map(|()| rendered)
    });
    Ok(match result {
        Ok(rendered) => rendered,
        Err(error) => {
            state.record_template_failure(name, &error);
            format!(
                "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n\n"
            )
        }
    })
}

pub(super) fn append_start(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    metadata: GenerationMetadata,
    (first_layer_bounds, mode_gcode): (Option<footprint::FirstLayerBounds>, &str),
) -> Result<i32, SliceError> {
    let source = &traversal.resolved.views.runtime_gcode.machine_start_gcode.0;
    let rendered = render_start_template(
        ("machine_start_gcode", source),
        state,
        traversal,
        metadata,
        first_layer_bounds,
    )?;
    state.start_gcode_filament = super::tool_transition::last_start_filament(&rendered);
    state.start_gcode_sets_nozzle_temperature = temperature::sets_temperature(
        &rendered,
        &["M104", "M109"],
        traversal.resolved.views.full.printer.gcode.gcode_flavor
            == crate::GCodeFlavor::RepRapFirmware,
    );
    let bed_cache = temperature::append_startup(output, traversal, &rendered, state);
    let custom = super::tags::Tags::of(traversal).custom() + "\n";
    output.extend_from_slice(custom.as_bytes());
    temperature::append_chamber_startup(output, traversal, &rendered, state.extruders.ids());
    // `GCodeOutputStream::writeln` (`GCode.cpp:6266-6270`) writes nothing for
    // an empty rendered template and otherwise appends exactly one newline.
    for gcode in [mode_gcode, &rendered] {
        if !gcode.is_empty() {
            output.extend_from_slice(gcode.as_bytes());
            if !gcode.ends_with('\n') {
                output.push(b'\n');
            }
        }
    }
    // `GCode.cpp:4379-4386`.
    if traversal.resolved.views.runtime_gcode.enable_pre_heating.0 {
        output.extend_from_slice(b"; MACHINE_START_GCODE_END\n");
    }
    if !super::tags::Tags::of(traversal).is_bbl() {
        append_exhaust_and_preamble(output, traversal, state);
    }
    Ok(bed_cache)
}

// `GCode.cpp:4439-4441`, `_print_first_layer_extruder_temperatures`:5553-5585.
pub(super) fn append_start_temperature_wait(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &motion::EmitState,
) {
    temperature::append_nozzle_temperatures(
        output,
        traversal,
        state.start_gcode_sets_nozzle_temperature,
        true,
        state,
    );
}

pub(super) fn append_completion_controls(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &motion::EmitState,
) {
    temperature::append_chamber_shutdown(output, traversal, state.extruders.ids());
    exhaust_fan::append_print_end(output, traversal, state);
}
/// `GCode.cpp:4468–4490,8444–8455`: emits during-print exhaust and the writer
/// preamble, then runs the silent `travel_to_z(z_offset)` and active-extruder
/// `reset_e(true)` before any initial `set_extruder` call (`:4520`).
pub(super) fn append_exhaust_and_preamble(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &mut motion::EmitState,
) {
    use crate::options::GCodeFlavor;
    exhaust_fan::append_print_start(output, traversal, state);
    let gcode = &traversal.resolved.views;
    output.extend_from_slice(b"G90\nG21\n");
    let marlin_family = matches!(
        gcode.full.printer.gcode.gcode_flavor,
        GCodeFlavor::MarlinLegacy
            | GCodeFlavor::MarlinFirmware
            | GCodeFlavor::Klipper
            | GCodeFlavor::RepRapSprinter
            | GCodeFlavor::RepRapFirmware
            | GCodeFlavor::Repetier
            | GCodeFlavor::Teacup
    );
    if marlin_family {
        if gcode.runtime_gcode.use_relative_e_distances.0 {
            output.extend_from_slice(b"M83 ; use relative distances for extrusion\n");
        } else {
            output.extend_from_slice(b"M82 ; use absolute distances for extrusion\nG92 E0");
            if gcode.full.process.print.gcode_comments.0 {
                output.extend_from_slice(b" ; reset extrusion distance");
            }
            output.push(b'\n');
            // `GCodeWriter::reset_e(true)` (`GCodeWriter.cpp:303,733-737`) clears
            // active E only once an extruder is selected (BBL runs `init_extruder`
            // at `:4418`; non-BBL selects later inside `set_extruder`).
            if state.extruder_selected {
                state.extruder.e_position = 0.0;
            }
        }
    }
    // `GCode::preamble` silent `travel_to_z(z_offset)` (`GCode.cpp:8452`):
    // sub-EPSILON deltas keep any start-template `position[2]` write-back.
    let current = state.writer_z.unwrap_or(0.0);
    if (state.options.z_offset - current).abs() >= 1e-4 {
        state.writer_z = Some(state.options.z_offset);
    } else if state.writer_z.is_none() {
        state.writer_z = Some(0.0);
    }
}
