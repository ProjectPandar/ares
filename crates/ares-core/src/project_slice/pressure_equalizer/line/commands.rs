//! Command bodies from PressureEqualizer.cpp::process_line.

use super::lex::{eatws_bytes, is_eol_byte, is_ws_or_eol_byte, parse_float_bytes, split_int};
use super::{E, F, GCodeLine, GCodeLineType, LineParser, X, Y, Z};

impl LineParser {
    pub(super) fn parse_g_command(
        &mut self,
        code: i32,
        tail: &str,
        buf: &mut GCodeLine,
    ) -> Result<(), &'static str> {
        match code {
            0 | 1 => self.parse_move(tail, buf)?,
            92 => self.parse_set_position(tail)?,
            10 | 22 => {
                buf.line_type = GCodeLineType::Retract;
                self.retracted = true;
            }
            11 | 23 => {
                buf.line_type = GCodeLineType::Unretract;
                self.retracted = false;
            }
            _ => {}
        }
        Ok(())
    }

    fn parse_move(&mut self, tail: &str, buf: &mut GCodeLine) -> Result<(), &'static str> {
        buf.adjustable_flow = self.opened_extrude_set_speed_block;
        let mut new_pos = self.current_pos;
        let mut changed = [false; 5];
        let mut tail = tail.as_bytes();
        while let Some(&byte) = tail.first() {
            if is_eol_byte(byte) {
                break;
            }
            let axis = byte.to_ascii_uppercase();
            tail = &tail[1..];
            let index = match axis {
                b'X' => X,
                b'Y' => Y,
                b'Z' => Z,
                b'E' => E,
                b'F' => F,
                _ => continue,
            };
            let (value, remainder) = parse_float_bytes(tail)?;
            tail = eatws_bytes(remainder);
            buf.pos_provided[index] = true;
            new_pos[index] = value;
            if index == E && self.use_relative_e_distances {
                new_pos[E] += self.current_pos[E];
            }
            changed[index] = new_pos[index] != self.current_pos[index];
        }
        if changed[E] {
            let diff = new_pos[E] - self.current_pos[E];
            if diff < 0.0 {
                buf.line_type = GCodeLineType::Retract;
                self.retracted = true;
            } else if !changed[X] && !changed[Y] && !changed[Z] {
                buf.line_type = GCodeLineType::Unretract;
                self.retracted = false;
            } else {
                debug_assert!(changed[X] || changed[Y]);
                buf.line_type = GCodeLineType::Extrude;
                let dx = new_pos[X] - self.current_pos[X];
                let dy = new_pos[Y] - self.current_pos[Y];
                let dz = new_pos[Z] - self.current_pos[Z];
                let de = new_pos[E] - self.current_pos[E];
                // volumetric rate = A_filament * F * L_e / L_xyz
                let len2 = dx * dx + dy * dy + dz * dz;
                let rate = self
                    .filament_crosssections
                    .get(self.current_extruder)
                    .copied()
                    .unwrap_or(0.0)
                    * new_pos[F]
                    * (de * de / len2).sqrt();
                buf.volumetric_extrusion_rate = rate;
                buf.volumetric_extrusion_rate_start = rate;
                buf.volumetric_extrusion_rate_end = rate;
            }
        } else if changed[X] || changed[Y] || changed[Z] {
            buf.line_type = GCodeLineType::Move;
        }
        self.current_pos = new_pos;
        Ok(())
    }

    fn parse_set_position(&mut self, tail: &str) -> Result<(), &'static str> {
        // G92: set a logical coordinate without moving.
        let mut tail = tail.as_bytes();
        while let Some(&byte) = tail.first() {
            if is_eol_byte(byte) {
                break;
            }
            let axis = byte.to_ascii_uppercase();
            tail = &tail[1..];
            let index = match axis {
                b'X' => Some(X),
                b'Y' => Some(Y),
                b'Z' => Some(Z),
                b'E' => Some(E),
                _ => None,
            };
            let Some(index) = index else {
                tail = eatws_bytes(tail);
                continue;
            };
            if is_ws_or_eol_byte(*tail.first().unwrap_or(&0)) {
                self.current_pos[index] = 0.0;
            } else {
                let (value, remainder) = parse_float_bytes(tail)?;
                self.current_pos[index] = value;
                tail = remainder;
            }
            tail = eatws_bytes(tail);
        }
        Ok(())
    }

    pub(super) fn parse_tool_change(&mut self, rest: &str, buf: &mut GCodeLine) {
        if let Some((new_extruder, _)) = split_int(rest) {
            if new_extruder as usize != self.current_extruder {
                self.current_extruder = new_extruder as usize;
                self.retracted = true;
                buf.line_type = GCodeLineType::ToolChange;
            } else {
                buf.line_type = GCodeLineType::Noop;
            }
        }
    }
}
