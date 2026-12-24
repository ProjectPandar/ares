use super::super::close_fan::close_fan_layers;
use super::{CoolingState, bridge_requests, feedrate};
use crate::{
    options::{InternalBridgeFanSpeed, PartCoolingFanRamp, PartCoolingFanRampConfig},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

impl CoolingState {
    pub(in crate::project_slice::gcode_emit) fn from_traversal(
        traversal: &PreparedPostClassicTraversal,
        writer: &super::super::motion::EmitState,
        hybrid: super::super::hybrid::HybridLookups,
    ) -> Self {
        let full = &traversal.resolved.views.full;
        let filament = &full.filament.print;
        let runtime = &traversal.resolved.views.runtime_gcode;
        // `CoolingBuffer.cpp:339-357` builds PerExtruderAdjustments per
        // extruder; fan option vectors are per filament and indexed by the
        // logical tool id (`get_at` falls back to the first value).
        let filament_count = full.filament.gcode.filament_diameter.0.len().max(1);
        let percent_at = |values: &[crate::OrcaFloat], index: usize| {
            values
                .get(index)
                .or_else(|| values.first())
                .map_or(0.0, |value| value.0.clamp(0.0, 100.0))
        };
        let int_at = |values: &[crate::OrcaInt], index: usize| {
            values
                .get(index)
                .or_else(|| values.first())
                .map_or(0, |value| value.0.max(0) as usize)
        };
        let bool_at = |values: &[crate::OrcaBool], index: usize| {
            values
                .get(index)
                .or_else(|| values.first())
                .is_some_and(|value| value.0)
        };
        let part_fan_ramp = (0..filament_count)
            .map(|index| {
                PartCoolingFanRamp::new(PartCoolingFanRampConfig {
                    min_speed: percent_at(&filament.fan_min_speed.0, index),
                    max_speed: percent_at(&filament.fan_max_speed.0, index),
                    full_speed_layer: int_at(&filament.full_fan_speed_layer.0, index) as u32,
                    close_fan_first_layers: close_fan_layers(
                        &filament.close_fan_the_first_x_layers.0,
                        index,
                    )
                    .max(0) as u32,
                    initial_layer_speed: filament
                        .initial_layer_fan_speed
                        .0
                        .get(index)
                        .or_else(|| filament.initial_layer_fan_speed.0.first())
                        .filter(|value| value.0 >= 0)
                        .map(|value| value.0.min(100) as u8),
                    layer_times_s: [
                        filament
                            .slow_down_layer_time
                            .0
                            .get(index)
                            .or_else(|| filament.slow_down_layer_time.0.first())
                            .map_or(0.0, |value| value.0),
                        filament
                            .fan_cooling_layer_time
                            .0
                            .get(index)
                            .or_else(|| filament.fan_cooling_layer_time.0.first())
                            .map_or(0.0, |value| value.0),
                    ],
                    fan_kickstart_s: runtime.fan_kickstart.0,
                    reduce_fan_stop_start_freq: bool_at(
                        &filament.reduce_fan_stop_start_freq.0,
                        index,
                    ),
                })
            })
            .collect();
        let gcode = &traversal.resolved.views.runtime_gcode;
        let slope = gcode.max_volumetric_extrusion_rate_slope.0;
        let equalizer = (slope > 0.0).then(|| {
            crate::project_slice::pressure_equalizer::PressureEqualizerPass::new(
                slope,
                gcode.max_volumetric_extrusion_rate_slope_segment_length.0,
                gcode.extrusion_rate_smoothing_external_perimeter_only.0,
                &gcode
                    .filament_diameter
                    .0
                    .iter()
                    .map(|value| value.0)
                    .collect::<Vec<f64>>(),
                gcode.use_relative_e_distances.0,
                full.process.gcode.high_precision_gcode.0,
            )
        });
        Self {
            hybrid,
            equalizer,
            part_speed: None,
            current_part_speed: None,
            belt_fan_off: false,
            provisional_part_speed: 0,
            pending_layer_index: None,
            equalized_layer_result: None,
            buffered_gcode: Vec::new(),
            rewritten_scratch: Vec::new(),
            part_fan_ramp,
            bridge_fan: (0..filament_count)
                .map(|index| bridge_requests::Config {
                    overhang: filament
                        .overhang_fan_speed
                        .0
                        .get(index)
                        .or_else(|| filament.overhang_fan_speed.0.first())
                        .map_or(100, |value| value.0.clamp(0, 100) as u8),
                    internal_bridge: filament
                        .internal_bridge_fan_speed
                        .0
                        .get(index)
                        .or_else(|| filament.internal_bridge_fan_speed.0.first())
                        .filter(|value| value.0 >= 0)
                        .map_or_else(InternalBridgeFanSpeed::fallback, |value| {
                            InternalBridgeFanSpeed::new(value.0.min(100) as u8)
                        }),
                })
                .collect(),
            additional_speed: None,
            additional_fan_speed: (0..filament_count)
                .map(|index| {
                    filament
                        .additional_cooling_fan_speed
                        .0
                        .get(index)
                        .or_else(|| filament.additional_cooling_fan_speed.0.first())
                        .map_or(0, |value| value.0.clamp(0, 100) as u8)
                })
                .collect(),
            auxiliary_fan: runtime.auxiliary_fan.0,
            part_cooling_fan_min_pwm: runtime.part_cooling_fan_min_pwm.0.clamp(0, 100) as u8,
            gcode_comments: full.process.print.gcode_comments.0,
            feedrate: feedrate::State::new(
                writer
                    .extruders
                    .ids()
                    .iter()
                    .map(|&id| {
                        (
                            id,
                            feedrate::Config {
                                enabled: filament
                                    .slow_down_for_layer_cooling
                                    .0
                                    .get(id)
                                    .or_else(|| filament.slow_down_for_layer_cooling.0.first())
                                    .is_none_or(|value| value.0),
                                target_time: filament
                                    .slow_down_layer_time
                                    .0
                                    .get(id)
                                    .or_else(|| filament.slow_down_layer_time.0.first())
                                    .map_or(5.0, |value| value.0)
                                    as f32,
                                minimum_speed: filament
                                    .slow_down_min_speed
                                    .0
                                    .get(id)
                                    .or_else(|| filament.slow_down_min_speed.0.first())
                                    .map_or(10.0, |value| value.0)
                                    as f32,
                                keep_outer_wall_speed: filament
                                    .dont_slow_down_outer_wall
                                    .0
                                    .get(id)
                                    .or_else(|| filament.dont_slow_down_outer_wall.0.first())
                                    .is_some_and(|value| value.0),
                                relative_e: runtime.use_relative_e_distances.0,
                                keep_markers: slope > 0.0,
                            },
                        )
                    })
                    .collect(),
                runtime
                    .travel_speed
                    .get_at(crate::options::mapped_extruder_id(
                        &traversal.resolved.views.full,
                        writer.initial_filaments.initial(),
                    )),
                super::super::motion::tool_selection::prefix(traversal),
                writer.initial_filaments.initial(),
            ),
        }
    }
}
