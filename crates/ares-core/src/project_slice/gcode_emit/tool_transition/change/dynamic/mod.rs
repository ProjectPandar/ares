//! Common dynamic fields from `GCode::set_extruder` (`7858–7898`).

mod flush;
mod travel;

use crate::options::vector_at;
use flush::{FlushContext, insert_flush};

use super::super::placeholders;
use super::{
    Context, motion,
    value::{Config, Value},
};

pub(in crate::project_slice::gcode_emit::tool_transition) fn insert(
    config: &mut Config,
    state: &motion::EmitState,
    old: Option<usize>,
    filament: usize,
    context: Context<'_>,
) -> Result<(), crate::SliceError> {
    let full = &context.traversal.resolved.views.full;
    let runtime = &context.traversal.resolved.views.runtime_gcode;
    let map = &full.project.gcode.filament_map.0;
    let is_bbl = context.traversal.resolved.is_bbl;
    let layer_id = i32::try_from(state.layer_chunk_index).unwrap_or(i32::MAX);
    for (name, number) in [
        ("previous_extruder", old.map_or(-1, |id| id as i64)),
        ("next_extruder", filament as i64),
        (
            "current_hotend",
            old.map_or(-1, |id| {
                i64::from(state.placeholder_hotend_id(is_bbl, id, layer_id))
            }),
        ),
        (
            "next_hotend",
            i64::from(state.placeholder_hotend_id(is_bbl, filament, layer_id)),
        ),
        ("current_filament_id", old.map_or(-1, |id| id as i64)),
        ("next_filament_id", filament as i64),
        (
            "current_nozzle_id",
            old.map_or(-1, |id| state.placeholder_nozzle_id(id, layer_id)),
        ),
        (
            "next_nozzle_id",
            state.placeholder_nozzle_id(filament, layer_id),
        ),
        ("layer_num", context.layer_num),
        ("toolchange_count", state.toolchange_count as i64),
        ("fan_speed", 0),
    ] {
        config.insert(name, Value::Integer(number));
    }
    let variants = &full.printer.gcode.printer_extruder_variant.0;
    config.insert(
        "old_extruder_variant",
        Value::String(extruder_variant(
            variants,
            old.map(|id| old_extruder(state, map, id)),
        )),
    );
    config.insert(
        "new_extruder_variant",
        Value::String(extruder_variant(variants, Some(extruder_of(map, filament)))),
    );
    config.insert(
        "relative_e_axis",
        Value::OptionBool(runtime.use_relative_e_distances.0),
    );
    let old_fi = old.map(|id| {
        motion::tool_selection::active_filament_config_index(state, context.traversal, id)
    });
    let new_fi =
        motion::tool_selection::active_filament_config_index(state, context.traversal, filament);
    for (name, number) in [
        ("layer_z", context.print_z),
        ("toolchange_z", context.print_z),
        ("max_layer_z", context.max_z),
        ("x_after_toolchange", state.x),
        ("y_after_toolchange", state.y),
        ("z_after_toolchange", state.writer_z.unwrap_or(0.0)),
        (
            "old_retract_length",
            old_fi.map_or(0.0, |fi| {
                float(&runtime.retraction_length, fi, "retraction_length")
            }),
        ),
        (
            "new_retract_length",
            float(&runtime.retraction_length, new_fi, "retraction_length"),
        ),
        (
            "old_retract_length_toolchange",
            old_fi.map_or(0.0, |fi| {
                float(
                    &runtime.retract_length_toolchange,
                    fi,
                    "retract_length_toolchange",
                )
            }),
        ),
        (
            "new_retract_length_toolchange",
            float(
                &runtime.retract_length_toolchange,
                new_fi,
                "retract_length_toolchange",
            ),
        ),
    ] {
        config.insert(name, Value::number(number));
    }
    let print = &full.filament.print;
    let (temp_key, temps) = if state.on_first_layer {
        (
            "nozzle_temperature_initial_layer",
            &print.nozzle_temperature_initial_layer,
        )
    } else {
        ("nozzle_temperature", &print.nozzle_temperature)
    };
    let (new_temp_key, new_temps) = if state.on_first_layer || context.print_z.abs() < 1e-4 {
        (
            "nozzle_temperature_initial_layer",
            &print.nozzle_temperature_initial_layer,
        )
    } else {
        ("nozzle_temperature", &print.nozzle_temperature)
    };
    config.insert(
        "old_filament_temp",
        Value::Integer(old_fi.map_or(0, |fi| {
            i64::from(vector_at::int_def(&temps.0, fi, temp_key))
        })),
    );
    config.insert(
        "new_filament_temp",
        Value::Integer(context.temperature_override.map_or_else(
            || i64::from(vector_at::int_def(&new_temps.0, new_fi, new_temp_key)),
            i64::from,
        )),
    );
    let diameter = runtime
        .filament_diameter
        .0
        .get(filament)
        .unwrap_or(&runtime.filament_diameter.0[0])
        .0;
    let area = (std::f64::consts::FRAC_PI_4 * diameter.powi(2)) as f32;
    let speed = |fi| {
        let maximum = &full.filament.gcode.filament_max_volumetric_speed.0;
        let speed = (60.0 * maximum.get(fi).unwrap_or(&maximum[0]).0 / f64::from(area)) as i64;
        if speed == 0 { 100 } else { speed }
    };
    config.insert(
        "old_filament_e_feedrate",
        Value::Integer(old_fi.map_or(200, speed)),
    );
    config.insert("new_filament_e_feedrate", Value::Integer(speed(new_fi)));
    // `GCode.cpp:11212,11219`: keyed on the new filament, overriding the
    // persistent placeholder for this render.
    let volumetric = placeholders::outer_wall_volumetric_speed(
        context.traversal,
        (
            filament,
            new_fi,
            crate::options::mapped_extruder_id(full, filament),
        ),
    )?;
    config.insert("outer_wall_volumetric_speed", Value::number(volumetric));
    // `z_hop_types[filament]` inside the template reads the merged
    // (printer base + `filament_z_hop_types` overlay) per-filament vector
    // as enum indices — `PrintConfig.cpp:7336-7390` moves it into the
    // filament option set and `GCode.cpp:800` compares against
    // `ZHopType` ordinals.
    let z_hop_types: Vec<Value> = runtime
        .z_hop_types
        .0
        .iter()
        .map(|value| {
            let index = match value {
                crate::ZHopType::Auto => 0,
                crate::ZHopType::Normal => 1,
                crate::ZHopType::Slope => 2,
                crate::ZHopType::Spiral => 3,
            };
            Value::Enum {
                index,
                text: crate::project_slice::gcode_emit::value::option_enum_text(
                    "z_hop_types",
                    index as usize,
                )
                .to_owned(),
            }
        })
        .collect();
    config.insert("z_hop_types", Value::List(z_hop_types));
    insert_flush(
        config,
        FlushContext {
            state,
            traversal: context.traversal,
            old,
            filament,
            filament_area: area,
        },
    );
    Ok(())
}

/// `GCode.cpp:11240–11245`: bind the outgoing setting and incoming writer state.
pub(super) fn insert_retractions(
    config: &mut Config,
    state: &motion::EmitState,
    old: Option<usize>,
    filament: usize,
    context: Context<'_>,
) {
    let filament_config = &context.traversal.resolved.views.full.filament;
    let old_fi = old.map(|id| {
        motion::tool_selection::active_filament_config_index(state, context.traversal, id)
    });
    super::super::bind_outgoing_nozzle_retraction(
        config,
        &filament_config.gcode.filament_retract_length_nc,
        old_fi,
    );
    config.insert(
        "new_extruder_retracted_length",
        Value::number(state.extruders.retracted_length(
            filament,
            &state.extruder,
            state.options.single_extruder_multi_material,
        )),
    );
}

fn float(values: &crate::OrcaFloats, id: usize, key: &str) -> f64 {
    f64::from(vector_at::float_def(&values.0, id, key) as f32)
}

/// `GCode.cpp:11232-11237`: the mapped extruder's variant string, or
/// empty when the extruder index is out of range (or there is no old
/// filament, whose extruder id upstream is -1).
fn extruder_variant(variants: &[String], extruder: Option<usize>) -> String {
    extruder
        .and_then(|index| variants.get(index))
        .cloned()
        .unwrap_or_default()
}

/// `Print::get_extruder_id` (`Print.cpp:3280-3288`): `filament_map[id]-1`
/// (1-based map), or 0 when the filament id is outside the map.
pub(super) fn extruder_of(map: &[crate::OrcaInt], filament: usize) -> usize {
    if filament < map.len() {
        (map[filament].0 - 1) as usize
    } else {
        0
    }
}

/// `GCode.cpp:11167`: the writer's head of the selected filament on this
/// layer, or the print-wide head of the filament that start G-code loaded.
fn old_extruder(state: &motion::EmitState, map: &[crate::OrcaInt], old: usize) -> usize {
    if state.extruder_selected {
        state.extruders.active_physical()
    } else {
        extruder_of(map, old)
    }
}
