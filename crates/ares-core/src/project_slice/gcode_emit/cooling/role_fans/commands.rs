use super::super::{CoolingState, additional_fan_pwm, clamped_part_speed, part_fan_pwm};

/// Inputs for `set_tool_fan`: layer coordinates shared by every ramp
/// evaluation plus the running baseline of the current tool.
pub(super) struct SetToolContext {
    pub(super) layer_index: usize,
    pub(super) layer_time: f64,
    pub(super) baseline: u8,
    pub(super) layer_open: bool,
}

impl CoolingState {
    /// `change_extruder_set_fan` for a mid-layer `TYPE_SET_TOOL`
    /// (`CoolingBuffer.cpp:733-822`): part then auxiliary commands, part
    /// speed first like `set_fan` then `set_additional_fan`. Returns the
    /// bytes to insert at the `T` line and the tool's baseline speed.
    pub(super) fn set_tool_fan(&mut self, context: SetToolContext, tool: usize) -> (Vec<u8>, u8) {
        let SetToolContext {
            layer_index,
            layer_time,
            baseline,
            layer_open,
        } = context;
        let fan_speed_new = if layer_open {
            self.ramp_for(tool, layer_index)
                .speed_for_layer_time(layer_index, Some(layer_time))
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let part_speed = fan_speed_new as u8;
        let additional_speed = if layer_open {
            self.additional_speed_for(tool, layer_index)
        } else {
            0
        };
        let mut replacement = Vec::new();
        let emit_part = f32::from(baseline) != fan_speed_new
            || self
                .current_part_speed
                .is_none_or(|speed| f32::from(speed) != fan_speed_new);
        if emit_part {
            replacement.extend_from_slice(&self.part_fan_command(part_speed));
            self.part_speed = Some(part_speed);
            self.current_part_speed = Some(part_speed);
        }
        if self.auxiliary_fan && self.additional_speed != Some(additional_speed) {
            let comment = match (self.gcode_comments, additional_speed == 0) {
                (false, _) => "",
                (true, true) => " ; disable additional fan ",
                (true, false) => " ; enable additional fan ",
            };
            replacement.extend_from_slice(
                format!(
                    "M106 P2 S{}{comment}\n",
                    additional_fan_pwm(additional_speed)
                )
                .as_bytes(),
            );
        }
        self.additional_speed = Some(additional_speed);
        (replacement, part_speed)
    }

    pub(super) fn resume_fan_commands(&mut self, has_request: bool) -> Vec<u8> {
        let mut replacement = Vec::new();
        // CoolingBuffer.cpp:890–898 sends auxiliary before the part fan.
        if self.auxiliary_fan
            && let Some(speed) = self.additional_speed
        {
            let comment = match (self.gcode_comments, speed == 0) {
                (false, _) => "",
                (true, true) => " ; disable additional fan ",
                (true, false) => " ; enable additional fan ",
            };
            replacement.extend_from_slice(
                format!("M106 P2 S{}{comment}\n", additional_fan_pwm(speed)).as_bytes(),
            );
        }
        if self.belt_fan_off {
            replacement.extend_from_slice(&self.set_part_fan(0));
        } else if !has_request && let Some(speed) = self.current_part_speed {
            replacement.extend_from_slice(&self.part_fan_command(speed));
        }
        replacement
    }

    // CoolingBuffer.cpp:917–924 reapplies an open belt band after T.
    pub(super) fn reapply_belt_fan(&mut self, output: &mut Vec<u8>) {
        if self.belt_fan_off {
            output.extend_from_slice(&self.set_part_fan(0));
        }
    }

    pub(super) fn set_gated_part_fan(&mut self, target: u8) -> Vec<u8> {
        self.set_part_fan(if self.belt_fan_off { 0 } else { target })
    }

    fn set_part_fan(&mut self, target: u8) -> Vec<u8> {
        // CoolingBuffer.cpp:1066–1071 compares the request, not clamped PWM bytes.
        if self.current_part_speed == Some(target) {
            return Vec::new();
        }
        let command = self.part_fan_command(target);
        self.current_part_speed = Some(target);
        command
    }

    fn part_fan_command(&self, target: u8) -> Vec<u8> {
        let emitted = clamped_part_speed(target, self.part_cooling_fan_min_pwm);
        let comment = if self.gcode_comments {
            if emitted == 0 {
                " ; disable fan"
            } else {
                " ; enable fan"
            }
        } else {
            ""
        };
        format!("M106 S{}{comment}\n", part_fan_pwm(emitted)).into_bytes()
    }
}
