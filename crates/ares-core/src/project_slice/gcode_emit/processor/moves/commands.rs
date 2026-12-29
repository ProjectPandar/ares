//! Tag comments and non-motion state commands of an input line
//! (`GCodeProcessor.cpp:4280-4334`, `:6534-6908`).
use super::super::motion::rrf_g10_parameters;
use super::super::motion_util::{command_word, has_word, is_command, strtod_word, word};
use super::MoveRecorder;
use super::RecordMode;
use super::dynamics;
use super::tags::ParsedLine;
use crate::options::GCodeFlavor;

impl MoveRecorder<'_> {
    /// Tag comments and the non-motion state commands of one input line.
    /// `position` is the machine XYZE at the start of the line.
    pub(in crate::project_slice::gcode_emit::processor) fn line(
        &mut self,
        source: usize,
        line: ParsedLine<'_>,
        g1_line_id: usize,
        position: [f64; 4],
    ) {
        if self.mode == RecordMode::StatsOnly {
            if let Some(comment) = line.comment {
                self.tag_state(source, comment, g1_line_id);
            }
            return;
        }
        let source_code = match line.comment {
            Some(comment) if comment.len() > 1 && comment.starts_with(['V', 'v']) => comment,
            Some(comment) => {
                if self.manual_filament_change
                    && let Some(command) = comment.strip_prefix(" MANUAL_TOOL_CHANGE ")
                    && command.starts_with('T')
                    && let Some(tool) = selected_tool(command)
                {
                    self.selected_tool = tool;
                }
                if line.raw.trim_start_matches([' ', '\t']).len() > 2 {
                    self.tag(source, line, g1_line_id, position);
                }
                return;
            }
            None => line.raw,
        };
        if self.mode != RecordMode::Full {
            return;
        }
        let code = source_code.split(';').next().unwrap_or_default().trim();
        let command = command_word(code);
        if let Some(tool) = selected_tool(command) {
            self.selected_tool = tool;
        }
        if ((self.flavor == GCodeFlavor::Sailfish && is_command(command, "M108"))
            || (self.flavor == GCodeFlavor::MakerWare && is_command(command, "M135")))
            && let Some(index) = line.raw.find('T')
            && let Some(tool) = selected_tool(&line.raw[index..])
        {
            self.selected_tool = tool;
        }
        if is_command(command, "M104") || is_command(command, "VM104") {
            if let Some(temperature) = strtod_word(code, 'S') {
                self.set_nozzle_temperature(code, temperature as f32);
            }
        } else if is_command(command, "M109") || is_command(command, "VM109") {
            if let Some(temperature) = strtod_word(code, 'R').or_else(|| strtod_word(code, 'S')) {
                self.set_nozzle_temperature(code, temperature as f32);
            }
        } else if is_command(command, "M106") {
            if !has_word(code, 'P') || word(code, 'P').is_some_and(|fan| fan as f32 == 1.0) {
                self.fan_speed = strtod_word(code, 'S')
                    .map_or(100.0, |speed| (100.0_f32 / 255.0) * speed as f32);
            }
        } else if is_command(command, "M107") {
            self.fan_speed = 0.0;
        } else if is_command(command, "G10")
            && self.flavor == GCodeFlavor::RepRapFirmware
            && rrf_g10_parameters(code)
        {
            self.set_rrf_g10_temperature(code);
        } else if let Some(value) = dynamics::pressure_advance(command, code, line.raw, self.flavor)
        {
            self.pressure_advance = value;
        }
    }

    fn set_rrf_g10_temperature(&mut self, code: &str) {
        let Some(temperature) = strtod_word(code, 'S') else {
            return;
        };
        let filament_id = strtod_word(code, 'P').map_or(self.filament as i32, |tool| tool as i32);
        let Some(slot) = usize::try_from(filament_id)
            .ok()
            .and_then(|id| self.extruder_temps.get_mut(id))
        else {
            return;
        };
        *slot = (temperature as f32).max(0.0);
    }

    fn set_nozzle_temperature(&mut self, code: &str, temperature: f32) {
        let filament_id = self.filament;
        let selected = if self.selected_tool >= 0 {
            self.selected_tool
        } else {
            filament_id as i32
        };
        let Some(tool) = strtod_word(code, 'T').map(|value| value as f32) else {
            self.extruder_temps[filament_id] = temperature;
            return;
        };
        if self.bbl_printer || self.is_imex || tool as i32 == selected {
            self.extruder_temps[filament_id] = temperature;
            return;
        }
        if tool >= 0.0 && (tool as usize) < self.extruder_temps.len() {
            self.extruder_temps[tool as usize] = temperature;
        }
    }

    pub(in crate::project_slice::gcode_emit::processor) fn elegoo_purge_temperature(
        &mut self,
        physical: usize,
        temperature: Option<f32>,
    ) {
        if self.mode == RecordMode::Full
            && let Some(temperature) = temperature
            && let Some(slot) = self.extruder_temps.get_mut(physical)
        {
            *slot = temperature;
        }
    }
}

fn selected_tool(command: &str) -> Option<i32> {
    let rest = command.strip_prefix(['T', 't'])?;
    let end = rest.bytes().take_while(u8::is_ascii_digit).count();
    let eid = rest.get(..end)?.parse::<u32>().ok()?;
    (eid <= 254).then_some(eid as i32)
}
