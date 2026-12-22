//! `WipeTower.cpp:3623–3802`: old-nozzle extrusion before Type1 filament change.
use super::{generator::Generator, result::NozzleChange, writer::Writer};
use crate::geometry::ClipperError;
use std::fmt::Write;

fn m632_line(dynamic: bool, filament: usize, nozzle_id: i32) -> String {
    let mut line = format!("M632 S{filament}");
    if dynamic && nozzle_id >= 0 {
        write!(line, " H{nozzle_id}").unwrap();
    }
    line.push_str(" M N\n");
    line
}

impl Generator<'_> {
    pub(super) fn change_nozzle(
        &mut self,
        old: usize,
        new: usize,
        solid: bool,
    ) -> Result<NozzleChange, ClipperError> {
        let width = self.plan.nozzle_perimeter;
        let change = self.plan.layers[self.index]
            .changes
            .iter()
            .find(|c| c.new == new);
        let step = if self.first_layer() || solid {
            width
        } else {
            self.plan.layers[self.index].spacing * self.plan.nozzle_gap(old, width)
        };
        let (length, depth) = change.map_or((0.0, 0.0), |c| (c.nozzle_length, c.nozzle_depth));
        let flow_at = |height: f32| {
            height * (width - height * (1.0 - std::f32::consts::PI / 4.0)) / self.filaments[0].area
        };
        let flow = flow_at(self.height);
        let bridge_flow = flow_at(0.2);
        let same_extruder = self.plan.same_extruder(old, new, self.index);
        let filament = &self.filaments[old];
        let max_e_speed = if same_extruder {
            filament.nozzle_ramming_speed
        } else {
            filament.extruder_ramming_speed
        };
        let speed = 60.0 * max_e_speed / flow;
        let mut speed = if solid { speed.min(2400.0) } else { speed };
        let mut bridge_speed = (60.0 * max_e_speed / bridge_flow).min(speed);
        let mut writer = self.new_writer(self.height, width, self.current);
        writer.flow = flow;
        writer.max_e_speed = max_e_speed;
        writer.set_y_shift(self.y_shift);
        writer.configure_accelerations(self.settings, self.index == 0, &self.plan, self.index);
        let old_nozzle = self.plan.nozzle_id(old, self.index);
        let new_nozzle = self.plan.nozzle_id(new, self.index);
        writeln!(
            writer.gcode,
            "; NOZZLE_CHANGE_START OF{old} NF{new} ON{old_nozzle} NN{new_nozzle}"
        )
        .unwrap();
        if same_extruder {
            writer.gcode.push_str(&m632_line(
                self.plan.dynamic_map(),
                new,
                self.plan.nozzle_id(new, self.index),
            ));
            if filament.nozzle_precool_temp != 0 {
                let tool = self.physical_tool(old);
                writer.format_line_m104(filament.nozzle_precool_temp, tool);
                writer.gcode.push_str("M106 S255\n");
            }
            writer.gcode.push_str("M633\n");
        }
        let block = self
            .plan
            .blocks
            .iter()
            .position(|b| b.category == self.filaments[old].category)
            .expect("old nozzle has a planned category block");
        self.current_block = Some(block);
        let y_offset = (width - self.plan.perimeter) / 2.0;
        let x_offset = self.plan.perimeter + y_offset;
        let lower = [x_offset, self.plan.blocks[block].current + y_offset];
        let opening = self.plan.width - 2.0 * x_offset;
        let right = lower[0] + opening;
        let upper = lower[1] + depth;
        writer.set_position(lower, [self.plan.width, self.plan.depth], 0.0);
        let planned_count = (length / opening).ceil() as i32;
        let count = if planned_count > 0 && solid {
            (f64::from((upper - lower[1] + y_offset) / width) + 1e-4).floor() as i32
        } else {
            planned_count
        };
        // WipeTower::ramming: use the adjusted row count for the cooling feed cap.
        if !same_extruder
            && count > 0
            && let Ok(head) = usize::try_from(self.plan.extruder_id(old, self.index))
            && let Some(duration) = filament.extruder_precool_time(
                &self.settings.printer.gcode.hotend_cooling_rate,
                head,
                self.first_layer(),
            )
        {
            let cap = (count as f32 * (right - lower[0])) / duration * 60.0;
            speed = speed.min(cap);
            bridge_speed = bridge_speed.min(cap);
        }
        self.left_to_right = true;
        let mut real_count = 0;
        let mut thick = false;
        while real_count < count {
            if self.thick_bridge(writer.position[1]) {
                writer.flow = bridge_flow;
                writer.gcode.push_str("; LAYER_HEIGHT: 0.200000\n");
                thick = true;
            }
            writer.extrude(
                [
                    if self.left_to_right { right } else { lower[0] },
                    writer.position[1],
                ],
                if thick { bridge_speed } else { speed },
            );
            real_count += 1;
            if real_count == count
                || writer.position[1] + step - upper + (width + self.plan.perimeter) / 2.0
                    > 1e-4_f32
            {
                break;
            }
            if thick {
                writer.flow = flow;
                writeln!(writer.gcode, "; LAYER_HEIGHT: {:.6}", self.height).unwrap();
                thick = false;
            }
            writer.extrude([writer.position[0], writer.position[1] + step], speed);
            self.left_to_right = !self.left_to_right;
        }
        if thick {
            writeln!(writer.gcode, "; LAYER_HEIGHT: {:.6}", self.height).unwrap();
        }
        writer.flow = flow;
        let mut wipe_path = Vec::new();
        if planned_count > 0 {
            self.plan.blocks[block].current += depth;
            self.plan.blocks[block].last_nozzle = Some(old);
            if same_extruder {
                writer.gcode.push_str(&m632_line(
                    self.plan.dynamic_map(),
                    new,
                    self.plan.nozzle_id(new, self.index),
                ));
            }
            let edge = if self.left_to_right {
                0.0
            } else {
                self.plan.width
            };
            if let Some(time) = self.plan.reverse_travel_time(old, new, self.index) {
                self.reverse_travel(&mut writer, [lower[0], right], (count, step), (speed, time));
            } else {
                let position = writer.rotated(writer.position);
                wipe_path.extend([position, [edge, position[1]]]);
            }
            if same_extruder {
                writer.gcode.push_str("M633\n");
            }
        }
        writeln!(
            writer.gcode,
            "; NOZZLE_CHANGE_END OF{old} NF{new} ON{old_nozzle} NN{new_nozzle}"
        )
        .unwrap();
        Ok(NozzleChange {
            start: writer.start,
            end: writer.rotated(writer.position),
            gcode: writer.gcode,
            wipe_path,
            is_extruder_change: !same_extruder,
        })
    }

    fn reverse_travel(
        &self,
        writer: &mut Writer,
        [left, right]: [f32; 2],
        (count, step): (i32, f32),
        (mut speed, time): (f32, f32),
    ) {
        let perimeter = self.plan.perimeter;
        let span = right - left - 2.0 * perimeter;
        speed *= 2.0;
        let mut remaining = time * speed / 60.0;
        let available = count as f32 * span;
        if available < remaining {
            speed *= available / remaining;
        }
        writer.travel([writer.position[0], writer.position[1] + step / 2.0], 0.0);

        let mut rightward = !self.left_to_right;
        for row in 0.. {
            remaining -= span;
            let offset = (-remaining).max(0.0);
            let x = if rightward {
                right - perimeter - offset
            } else {
                left + perimeter + offset
            };
            writer.travel([x, writer.position[1]], speed);
            if remaining < 1e-4 || row == count - 1 {
                break;
            }
            writer.travel([writer.position[0], writer.position[1] - step], 0.0);
            rightward = !rightward;
        }
    }
}
