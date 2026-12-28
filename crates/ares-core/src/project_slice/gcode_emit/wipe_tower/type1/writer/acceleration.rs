//! `WipeTower.cpp:1489-1551,2921-2932,4513-4525`: writer acceleration state.
use super::super::plan::Plan;
use super::Writer;
use crate::{FloatOrPercent, GCodeFlavor, ProjectSettings};
use std::fmt::Write;

fn normal_acceleration(settings: &ProjectSettings, slot: usize, first_layer: bool) -> f64 {
    let object = &settings.process.object;
    let values = if first_layer {
        &object.initial_layer_acceleration
    } else {
        &object.default_acceleration
    };
    values.0.get(slot).map_or(0.0, |_| values.get_at(slot))
}

fn travel_acceleration(settings: &ProjectSettings, slot: usize, first_layer: bool) -> f64 {
    let object = &settings.process.object;
    let gcode = &settings.process.gcode;
    if !first_layer {
        let values = &object.travel_acceleration;
        return values.0.get(slot).map_or(0.0, |_| values.get_at(slot));
    }
    if slot >= gcode.initial_layer_travel_acceleration.0.len()
        && !gcode.initial_layer_travel_acceleration.0.is_empty()
    {
        return 0.0;
    }
    let base = object.travel_acceleration.get_at(slot);
    match crate::options::vector_at::fop_at(
        &gcode.initial_layer_travel_acceleration,
        slot,
        "initial_layer_travel_acceleration",
    ) {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(value) => base * value.0 / 100.0,
    }
}

impl Writer {
    pub(in super::super) fn configure_accelerations(
        &mut self,
        settings: &ProjectSettings,
        first_layer: bool,
        plan: &Plan,
        layer: usize,
    ) {
        let gcode = &settings.process.gcode;
        self.accelerations = (0..settings.filament.gcode.filament_colour.0.len())
            .map(|tool| {
                let extruder = plan.extruder_id(tool, layer);
                if extruder < 0 {
                    return [0, 0];
                }
                let slot = extruder as usize;
                let normal = normal_acceleration(settings, slot, first_layer);
                let travel = travel_acceleration(settings, slot, first_layer);
                [(normal + 0.5).floor() as u32, (travel + 0.5).floor() as u32]
            })
            .collect();
        self.max_acceleration = settings
            .printer
            .machine
            .machine_max_acceleration_extruding
            .0[0]
            .0 as u32;
        self.flavor = settings.printer.gcode.gcode_flavor;
        self.accel_to_decel = gcode.accel_to_decel_enable.0;
        self.accel_to_decel_factor = gcode.accel_to_decel_factor.0 as f32;
    }

    pub(super) fn set_acceleration(&mut self, travel: bool) {
        if self.accelerations.is_empty() {
            return;
        }
        let mut acceleration = self.accelerations[self.tool][usize::from(travel)];
        if self.max_acceleration > 0 {
            acceleration = acceleration.min(self.max_acceleration);
        }
        if acceleration == 0 || acceleration == self.last_acceleration {
            return;
        }
        self.last_acceleration = acceleration;
        match self.flavor {
            GCodeFlavor::Repetier => {
                writeln!(self.gcode, "M201 X{acceleration} Y{acceleration}").unwrap();
                writeln!(self.gcode, "M202 X{acceleration} Y{acceleration}").unwrap();
            }
            GCodeFlavor::RepRapFirmware | GCodeFlavor::MarlinFirmware => {
                writeln!(self.gcode, "M204 P{acceleration}").unwrap();
            }
            GCodeFlavor::Klipper if self.accel_to_decel => {
                let mut command = format!("SET_VELOCITY_LIMIT ACCEL={acceleration}");
                crate::project_slice::gcode_emit::klipper_acceleration::append_klipper_accel_to_decel(
                    &mut command,
                    acceleration,
                    f64::from(self.accel_to_decel_factor),
                );
                writeln!(self.gcode, "{command}").unwrap();
            }
            _ => writeln!(self.gcode, "M204 S{acceleration}").unwrap(),
        }
    }
}
