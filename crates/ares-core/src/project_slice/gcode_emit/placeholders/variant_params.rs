//! `GCode::update_placeholder_parser_with_variant_params` (`GCode.cpp:10921-10988`).

use std::{collections::HashMap, sync::Arc};

use crate::{
    Nullable, ProjectPrimeVolumeMode, SliceError,
    project_slice::{
        gcode_emit::{
            motion::tool_selection::filament_config_index,
            tool_ordering::layered_group::LayeredNozzleGroupResult, value::Value,
        },
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::volumetric::outer_wall_volumetric_speed;

#[derive(Clone, Debug)]
pub(in crate::project_slice::gcode_emit) struct VariantPlaceholders {
    pub(in crate::project_slice::gcode_emit) entries: Arc<HashMap<String, Value>>,
    pub(in crate::project_slice::gcode_emit) config_indices: Vec<usize>,
    pub(in crate::project_slice::gcode_emit) layer: usize,
    initial_outer_wall_volumetric_speed: Option<f64>,
}

impl VariantPlaceholders {
    pub(in crate::project_slice::gcode_emit) fn new(
        traversal: &PreparedPostClassicTraversal,
        group: &LayeredNozzleGroupResult,
        non_support: usize,
    ) -> Result<Self, SliceError> {
        let full = &traversal.resolved.views.full;
        let fi = filament_config_index(traversal, Some(group), non_support, 0);
        let speed = outer_wall_volumetric_speed(
            traversal,
            (
                non_support,
                fi,
                crate::options::mapped_extruder_id(full, non_support),
            ),
        )?;
        Ok(Self::build(traversal, group, 0, Some(speed)))
    }

    pub(in crate::project_slice::gcode_emit) fn for_layer(
        &self,
        traversal: &PreparedPostClassicTraversal,
        group: &LayeredNozzleGroupResult,
        layer: usize,
    ) -> Self {
        if self.layer == layer {
            return self.clone();
        }
        Self::build(
            traversal,
            group,
            layer,
            self.initial_outer_wall_volumetric_speed,
        )
    }

    pub(in crate::project_slice::gcode_emit) fn index_for(&self, filament: usize) -> usize {
        self.config_indices.get(filament).copied().unwrap_or(0)
    }

    fn build(
        traversal: &PreparedPostClassicTraversal,
        group: &LayeredNozzleGroupResult,
        layer: usize,
        initial_outer_wall_volumetric_speed: Option<f64>,
    ) -> Self {
        let full = &traversal.resolved.views.full;
        let runtime = &traversal.resolved.views.runtime_gcode;
        let filament = &full.filament.gcode;
        let print = &full.filament.print;
        let num_filaments = filament.filament_type.0.len();
        let config_indices = (0..num_filaments)
            .map(|id| filament_config_index(traversal, Some(group), id, layer))
            .collect::<Vec<_>>();

        let mut entries = HashMap::with_capacity(24 * (num_filaments + 1));
        if num_filaments > 0 {
            let max_v = floats(&filament.filament_max_volumetric_speed.0, &config_indices);
            let range_high = ints(&print.nozzle_temperature_range_high.0, &config_indices);
            let initial_temps = ints(&print.nozzle_temperature_initial_layer.0, &config_indices);

            insert_list(
                &mut entries,
                "filament_max_volumetric_speed",
                float_values(&max_v),
            );
            insert_list(
                &mut entries,
                "filament_pre_cooling_temperature",
                nullable_int_values(&filament.filament_pre_cooling_temperature, &config_indices),
            );
            insert_list(
                &mut entries,
                "filament_pre_cooling_temperature_nc",
                nullable_int_values(
                    &filament.filament_pre_cooling_temperature_nc,
                    &config_indices,
                ),
            );
            insert_list(
                &mut entries,
                "filament_cooling_before_tower",
                nullable_float_values(&filament.filament_cooling_before_tower, &config_indices),
            );
            insert_list(
                &mut entries,
                "nozzle_temperature_initial_layer",
                int_values(&initial_temps),
            );
            insert_list(
                &mut entries,
                "nozzle_temperature",
                int_values(&ints(&print.nozzle_temperature.0, &config_indices)),
            );
            insert_list(
                &mut entries,
                "first_layer_temperature",
                int_values(&initial_temps),
            );
            insert_list(
                &mut entries,
                "pressure_advance",
                float_values(&floats(&filament.pressure_advance.0, &config_indices)),
            );
            insert_list(
                &mut entries,
                "enable_pressure_advance",
                bool_values(&filament.enable_pressure_advance.0, &config_indices),
            );
            insert_list(
                &mut entries,
                "fan_min_speed",
                float_values(&floats(&print.fan_min_speed.0, &config_indices)),
            );
            insert_list(
                &mut entries,
                "fan_max_speed",
                float_values(&floats(&print.fan_max_speed.0, &config_indices)),
            );
            insert_list(
                &mut entries,
                "additional_cooling_fan_speed",
                int_values(&ints(
                    &print.additional_cooling_fan_speed.0,
                    &config_indices,
                )),
            );
            insert_list(
                &mut entries,
                "filament_minimal_purge_on_wipe_tower",
                float_values(&floats(
                    &filament.filament_minimal_purge_on_wipe_tower.0,
                    &config_indices,
                )),
            );
            insert_list(
                &mut entries,
                "filament_multitool_ramming",
                bool_values(&filament.filament_multitool_ramming.0, &config_indices),
            );
            insert_list(
                &mut entries,
                "filament_multitool_ramming_volume",
                float_values(&floats(
                    &filament.filament_multitool_ramming_volume.0,
                    &config_indices,
                )),
            );
            insert_list(
                &mut entries,
                "filament_multitool_ramming_flow",
                float_values(&floats(
                    &filament.filament_multitool_ramming_flow.0,
                    &config_indices,
                )),
            );
            insert_list(
                &mut entries,
                "nozzle_temperature_range_low",
                int_values(&ints(
                    &print.nozzle_temperature_range_low.0,
                    &config_indices,
                )),
            );
            insert_list(
                &mut entries,
                "nozzle_temperature_range_high",
                int_values(&range_high),
            );
            insert_list(
                &mut entries,
                "retraction_distances_when_cut",
                float_values(&floats(
                    &runtime.retraction_distances_when_cut.0,
                    &config_indices,
                )),
            );

            let flush_speeds = config_indices
                .iter()
                .enumerate()
                .map(
                    |(i, &fi)| match get_at(&filament.filament_flush_volumetric_speed, fi) {
                        Some(Nullable::Value(value)) if value.0 != 0.0 => value.0,
                        _ => max_v[i],
                    },
                )
                .collect::<Vec<_>>();
            insert_list(
                &mut entries,
                "flush_volumetric_speeds",
                float_values(&flush_speeds),
            );

            let flush_source = match full.project.print.prime_volume_mode {
                ProjectPrimeVolumeMode::Fast => &filament.filament_flush_temp_fast,
                ProjectPrimeVolumeMode::Default | ProjectPrimeVolumeMode::Saving => {
                    &filament.filament_flush_temp
                }
            };
            let flush_temps = config_indices
                .iter()
                .enumerate()
                .map(|(i, &fi)| match get_at(flush_source, fi) {
                    Some(Nullable::Value(value)) if value.0 != 0 => value.0,
                    _ => range_high[i],
                })
                .collect::<Vec<_>>();
            insert_list(&mut entries, "flush_temperatures", int_values(&flush_temps));
        }

        if let Some(speed) = initial_outer_wall_volumetric_speed {
            entries.insert(
                "outer_wall_volumetric_speed".to_owned(),
                Value::number(speed),
            );
        }

        Self {
            entries: Arc::new(entries),
            config_indices,
            layer,
            initial_outer_wall_volumetric_speed,
        }
    }
}

fn insert_list(entries: &mut HashMap<String, Value>, key: &str, values: Vec<Value>) {
    for (index, item) in values.iter().enumerate() {
        entries.insert(format!("{key}_{index}"), item.clone());
    }
    entries.insert(key.to_owned(), Value::List(values));
}

fn get_at<T>(values: &[T], index: usize) -> Option<&T> {
    values.get(index).or_else(|| values.first())
}

fn floats(values: &[crate::OrcaFloat], indices: &[usize]) -> Vec<f64> {
    indices
        .iter()
        .map(|&fi| get_at(values, fi).map_or(0.0, |v| v.0))
        .collect()
}

fn ints(values: &[crate::OrcaInt], indices: &[usize]) -> Vec<i32> {
    indices
        .iter()
        .map(|&fi| get_at(values, fi).map_or(0, |v| v.0))
        .collect()
}

fn float_values(values: &[f64]) -> Vec<Value> {
    values.iter().copied().map(Value::number).collect()
}

fn int_values(values: &[i32]) -> Vec<Value> {
    values
        .iter()
        .map(|&value| Value::Integer(i64::from(value)))
        .collect()
}

fn bool_values(values: &[crate::OrcaBool], indices: &[usize]) -> Vec<Value> {
    indices
        .iter()
        .map(|&fi| Value::option_bool(get_at(values, fi).is_some_and(|v| v.0)))
        .collect()
}

fn nullable_int_values(values: &[Nullable<crate::OrcaInt>], indices: &[usize]) -> Vec<Value> {
    indices
        .iter()
        .map(|&fi| match get_at(values, fi) {
            Some(Nullable::Value(value)) => Value::Integer(i64::from(value.0)),
            _ => Value::Nil,
        })
        .collect()
}

fn nullable_float_values(values: &[Nullable<crate::OrcaFloat>], indices: &[usize]) -> Vec<Value> {
    indices
        .iter()
        .map(|&fi| match get_at(values, fi) {
            Some(Nullable::Value(value)) => Value::number(value.0),
            _ => Value::Nil,
        })
        .collect()
}
