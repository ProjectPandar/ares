//! `WipeTower.cpp:1541–1610`: Type1 filament state (no Type2 ramming setup).
use super::super::filament::at;
use crate::{Nullable, NullableFloats, ProjectSettings, options::FilamentGCodeSourceOptions};

pub(super) struct Ramming {
    pub(super) length: [f32; 2],
    pub(super) time: [f32; 2],
}

impl Ramming {
    pub(super) fn new(gcode: &FilamentGCodeSourceOptions, tool: usize) -> Self {
        Self {
            length: [
                &gcode.filament_change_length,
                &gcode.filament_change_length_nc,
            ]
            .map(|length| at(&length.0, tool).0 as f32),
            time: [
                &gcode.filament_ramming_travel_time,
                &gcode.filament_ramming_travel_time_nc,
            ]
            .map(|time| match at(time, tool) {
                Nullable::Nil => 0.0,
                Nullable::Value(time) => time.0 as f32,
            }),
        }
    }
}

pub(super) struct Filament {
    pub(super) material: String,
    pub(super) category: i32,
    pub(super) soluble: bool,
    pub(super) temperature: i32,
    pub(super) first_temperature: i32,
    pub(super) interface_temperature: i32,
    pub(super) interface_distance: f32,
    pub(super) petg_pre_extrusion_offset_dist: f32,
    pub(super) interface_length: f32,
    pub(super) ironing_area: f32,

    pub(super) area: f32,
    pub(super) max_e_speed: f32,
    pub(super) extruder_ramming_speed: f32,
    pub(super) nozzle_ramming_speed: f32,
    extruder_precool_target: Option<i32>,
    pub(super) nozzle_precool_temp: i32,
    pub(super) retract_length: f32,
    pub(super) retract_speed: f32,
    pub(super) wipe_distance: f32,
}

impl Filament {
    pub(super) fn new(
        settings: &ProjectSettings,
        index: usize,
        (retract_length, retract_speed, wipe_distance): (f32, f32, f32),
    ) -> Self {
        let g = &settings.filament.gcode;
        let p = &settings.filament.print;
        let chosen = settings.process.print.wipe_tower_filament.0;
        let diameter = at(&g.filament_diameter.0, index).0;
        let area = (std::f64::consts::FRAC_PI_4 * diameter.powi(2)) as f32;
        let first_diameter = g.filament_diameter.0[0].0;
        let first_area = (std::f64::consts::FRAC_PI_4 * first_diameter.powi(2)) as f32;
        let maximum = at(&g.filament_max_volumetric_speed.0, index).0 as f32;
        let [extruder_ramming_speed, nozzle_ramming_speed] = [
            &g.filament_ramming_volumetric_speed,
            &g.filament_ramming_volumetric_speed_nc,
        ]
        .map(|rates| {
            let volume = match at(rates, index) {
                Nullable::Value(speed) if (speed.0 + 1.0).abs() >= 1e-4 => speed.0 as f32,
                _ => maximum,
            };
            volume / first_area
        });
        let pre_heating = settings.printer.gcode.enable_pre_heating.0;
        let extruder_precool_target = match at(&g.filament_pre_cooling_temperature, index) {
            Nullable::Value(temp) if pre_heating && temp.0 != 0 => Some(temp.0),
            _ => None,
        };
        let nozzle_precool_temp = match at(&g.filament_pre_cooling_temperature_nc, index) {
            Nullable::Value(temp) if pre_heating => temp.0,
            _ => 0,
        };
        use crate::options::vector_at;
        let tower_interface = settings.process.print.enable_tower_interface_features.0;
        let interface = if tower_interface {
            vector_at::int_def(
                &g.filament_tower_interface_print_temp.0,
                index,
                "filament_tower_interface_print_temp",
            )
        } else {
            vector_at::int_def(&p.nozzle_temperature.0, index, "nozzle_temperature")
        };
        let configured_distance =
            vector_at::float_or(&g.filament_tower_interface_pre_extrusion_dist.0, index, 0.0)
                as f32;
        let (interface_distance, interface_length) = if tower_interface {
            (
                configured_distance,
                vector_at::float_def(
                    &g.filament_tower_interface_pre_extrusion_length.0,
                    index,
                    "filament_tower_interface_pre_extrusion_length",
                ) as f32,
            )
        } else {
            (0.0, 0.0)
        };
        Self {
            material: vector_at::str_def(&g.filament_type.0, index, "filament_type").to_owned(),
            category: at(&g.filament_adhesiveness_category.0, index).0,
            soluble: if chosen == 0 {
                vector_at::bool_def(&g.filament_soluble.0, index, "filament_soluble")
            } else {
                index != (chosen - 1) as usize
            },
            temperature: vector_at::int_def(&p.nozzle_temperature.0, index, "nozzle_temperature"),
            first_temperature: vector_at::int_def(
                &p.nozzle_temperature_initial_layer.0,
                index,
                "nozzle_temperature_initial_layer",
            ),
            interface_temperature: if interface == -1 {
                vector_at::int_def(
                    &p.nozzle_temperature_range_high.0,
                    index,
                    "nozzle_temperature_range_high",
                )
            } else {
                interface
            },
            interface_distance,
            petg_pre_extrusion_offset_dist: configured_distance,
            interface_length,
            ironing_area: vector_at::float_or(&g.filament_tower_ironing_area.0, index, 0.0) as f32,

            area,
            max_e_speed: if maximum == 0.0 {
                f32::MAX
            } else {
                maximum / first_area
            },
            extruder_ramming_speed,
            nozzle_ramming_speed,
            extruder_precool_target,
            nozzle_precool_temp,
            retract_length,
            retract_speed,
            wipe_distance,
        }
    }

    /// `WipeTower.cpp:2142–2165,3711–3723`.
    pub(super) fn extruder_precool_time(
        &self,
        rates: &NullableFloats,
        head: usize,
        first_layer: bool,
    ) -> Option<f32> {
        let target = self.extruder_precool_target? as f32;
        let Nullable::Value(rate) = rates.0.get(head).or_else(|| rates.0.first())? else {
            return None;
        };
        let duration = |temperature: i32| (temperature as f32 - target).max(0.0) / rate.0 as f32;
        let first = duration(self.first_temperature);
        if first_layer && first > 1e-4 {
            return Some(first);
        }
        let normal = duration(self.temperature);
        (normal > 1e-4).then_some(normal)
    }
}
