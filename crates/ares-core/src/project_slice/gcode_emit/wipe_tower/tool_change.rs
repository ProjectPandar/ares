//! `WipeTower2::tool_change`, `toolchange_Change` and `toolchange_Load`.
use super::{
    generator::Generator,
    geometry::BoxCoordinates,
    result::ToolChangeResult,
    writer::{Extrude, Writer},
};
use crate::geometry::ClipperError;
use std::fmt::Write as _;

pub(super) const WAIT_TAG: &str = ";_WAIT_FOR_TEMP_ON_WIPE_TOWER";

pub(super) enum ThermalWait {
    Priming(i32),
    Tower { target: i32, park: Option<[f32; 2]> },
}

impl Generator<'_> {
    pub(super) fn tool_change(
        &mut self,
        tool: Option<usize>,
    ) -> Result<ToolChangeResult, ClipperError> {
        let old_tool = self.current_tool;
        let interface = self
            .settings
            .process
            .print
            .enable_tower_interface_features
            .0
            && self.current_interface;
        let (mut volume, area, ramming_depth) = tool
            .and_then(|tool| {
                self.plan.layers[self.layer_index]
                    .changes
                    .iter()
                    .find(|c| c.new_tool == tool)
            })
            .map_or((0.0, 0.0, 0.0), |change| {
                (
                    change.wipe_volume,
                    change.required_depth,
                    change.ramming_depth,
                )
            });
        if interface && let Some(tool) = tool {
            let filament = &self.filaments[tool];
            if filament.interface_purge > 0.0 {
                volume += filament.interface_purge * filament.area;
            }
        }
        let perimeter = self.plan.perimeter_width;
        let bounds = BoxCoordinates::new(
            [perimeter / 2.0; 2],
            [
                self.plan.width - perimeter,
                if tool.is_some() {
                    area + self.depth_traversed - 0.5 * perimeter
                } else {
                    self.plan.depth - perimeter
                },
            ],
        );
        let mut writer = self.writer();
        writer.set_y_shift(self.y_shift);
        writer
            .gcode
            .push_str(";--------------------\n; CP TOOLCHANGE START\n");
        if let Some(tool) = tool {
            writer.gcode.push_str(&format!("; toolchange #{}\n; material : {} -> {}\n;--------------------\n; WIPE_TOWER_START\n", self.tool_changes + 1, self.filaments[old_tool].material, self.filaments[tool].material));
        }
        writer.speed_override_backup();
        writer.speed_override(100);
        writer.set_initial_position(
            self.toolchange_entry_pos(self.depth_traversed, ramming_depth, self.is_first_layer()),
            [self.plan.width, self.plan.depth],
            self.rotation,
        );
        let trimpot = self.settings.printer.gcode.single_extruder_multi_material.0
            && self.settings.printer.gcode.high_current_on_filament_swap.0;
        if trimpot {
            writer.trimpot(750);
        }
        if let Some(tool) = tool {
            let semm = self.settings.printer.gcode.single_extruder_multi_material.0;
            let ramming = (semm && self.plan.ramming) || self.filaments[old_tool].multitool_ramming;
            let boundary_wipe_start = ramming && !semm && self.use_gap_wall();
            let fill_box = !ramming || boundary_wipe_start;
            let first = self.is_first_layer();
            let temperature = if first {
                self.filaments[tool].first_temperature
            } else {
                self.filaments[tool].temperature
            };
            let old_temperature = if first {
                self.filaments[old_tool].first_temperature
            } else {
                self.filaments[old_tool].temperature
            };
            self.unload(&mut writer, bounds, old_temperature, temperature);
            let filament = &self.filaments[tool];
            let interface_temp = filament.interface_temperature;
            let target = if interface && interface_temp > 0 {
                interface_temp
            } else if temperature == 0 {
                filament.first_temperature
            } else {
                temperature
            };
            let wait_enabled = super::wait_for_temp_enabled(self.settings);
            let wait = if wait_enabled && target > 0 {
                Some(ThermalWait::Tower {
                    target,
                    park: self.thermal_park(&writer)?,
                })
            } else {
                None
            };
            self.change(&mut writer, tool, wait);
            self.load(&mut writer, bounds);
            writer.travel([writer.position[0], writer.position[1] - perimeter], 0.0);
            let filament = &self.filaments[tool];
            let cooldown = self
                .settings
                .process
                .print
                .enable_tower_interface_cooldown_during_tower
                .0;
            let change_interface_temperature =
                interface && interface_temp > 0 && interface_temp != temperature;
            if change_interface_temperature && !wait_enabled {
                writer.set_temperature(interface_temp, true, None, true);
            }
            if change_interface_temperature && cooldown {
                writer.set_temperature(
                    temperature,
                    false,
                    None,
                    self.flavor != crate::GCodeFlavor::Klipper,
                );
            }
            if interface && filament.interface_distance > 0.0 && filament.interface_length > 0.0 {
                writer.extrude_explicit(
                    [
                        (writer.position[0] + filament.interface_distance)
                            .clamp(bounds.lower[0], bounds.upper[0]),
                        writer.position[1],
                    ],
                    Extrude {
                        amount: filament.interface_length,
                        feedrate: 600.0,
                        record: false,
                        limit: true,
                    },
                );
            }
            self.wipe(&mut writer, bounds, volume, (interface, false, fill_box));
            if change_interface_temperature && !cooldown {
                writer.set_temperature(
                    temperature,
                    false,
                    None,
                    self.flavor != crate::GCodeFlavor::Klipper,
                );
            }
            writer.gcode.push_str("; WIPE_TOWER_END\n");
            self.tool_changes += 1;
        } else {
            let temperature = self.filaments[old_tool].temperature;
            self.unload(&mut writer, bounds, temperature, temperature);
        }
        self.depth_traversed += area;
        if trimpot {
            writer.trimpot(550);
        }
        writer.speed_override_restore();
        writer.feedrate(self.travel_speed * 60.0);
        Writer::flush_planner_queue(&mut writer.gcode, self.flavor);
        writer
            .gcode
            .push_str("G92 E0\n; CP TOOLCHANGE END\n;------------------\n\n\n");
        self.used_filament[self.current_tool] += writer.take_used_filament();
        let mut result = self.result(
            writer,
            old_tool,
            super::result::Kind::Change { contact: interface },
        );
        result.unretract_on_arrival =
            (self.settings.printer.gcode.single_extruder_multi_material.0 && self.plan.ramming)
                || self.filaments[old_tool].multitool_ramming;
        Ok(result)
    }

    pub(super) fn change(&mut self, writer: &mut Writer, tool: usize, wait: Option<ThermalWait>) {
        self.used_filament[self.current_tool] += writer.take_used_filament();
        writer
            .gcode
            .push_str("[restore_layer_z_before_toolchange]\n[change_filament_gcode]\n");
        if self.mk4_mmu3 {
            writer.switch_filament_monitoring(true);
        }
        if let Some(ThermalWait::Tower { target, park }) = wait {
            if let Some(park) = park {
                self.change_travel(writer, park);
            }
            writer.set_temperature(target, true, Some(WAIT_TAG), true);
        }
        self.change_travel(writer, writer.rotated(writer.position));
        if let Some(ThermalWait::Priming(target)) = wait {
            writer.set_temperature(target, true, Some(WAIT_TAG), true);
        }
        writer
            .gcode
            .push_str("[deretraction_from_wipe_tower_generator]\n");
        writer.set_tool(tool, self.filaments[tool].max_e_speed);
        Writer::flush_planner_queue(&mut writer.gcode, self.flavor);
        self.current_tool = tool;
    }

    fn change_travel(&self, writer: &mut Writer, [x, y]: [f32; 2]) {
        writer.feedrate(self.travel_speed * 60.0);
        writeln!(
            writer.gcode,
            "G1 X{} Y{}_GCODE_WIPE_TOWER_NEVER_SKIP_TAG",
            super::super::format_processor_float(f64::from(x)),
            super::super::format_processor_float(f64::from(y)),
        )
        .unwrap();
    }

    pub(super) fn load(&self, writer: &mut Writer, bounds: BoxCoordinates) {
        let config = &self.settings.printer.gcode;
        if config.single_extruder_multi_material.0
            && self.plan.ramming
            && (config.parking_pos_retraction.0 != 0.0 || config.extra_loading_move.0 != 0.0)
        {
            let filament = &self.filaments[self.current_tool];
            let xl = bounds.lower[0] + self.plan.perimeter_width * 0.75;
            let xr = bounds.upper[0] - self.plan.perimeter_width * 0.75;
            let old_x = writer.position[0];
            let turning = if old_x - xl < xr - old_x { xr } else { xl };
            let distance =
                config.parking_pos_retraction.0 as f32 + config.extra_loading_move.0 as f32;
            writer.gcode.push_str("; CP TOOLCHANGE LOAD\n");
            writer.suppress_preview = true;
            writer.load(0.2 * distance, 60.0 * filament.loading_start);
            writer.load_move_x(turning, 0.7 * distance, filament.loading_speed, 50.0);
            writer.load_move_x(old_x, 0.1 * distance, 0.1 * filament.loading_speed, 50.0);
            writer.travel([old_x, writer.position[1]], 0.0);
            writer.suppress_preview = false;
            if config.high_current_on_filament_swap.0 {
                writer.trimpot(550);
            }
        }
    }
}
