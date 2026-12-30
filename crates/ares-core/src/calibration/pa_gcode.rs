//! Minimal `GCodeWriter` surface used by the pressure-advance calibration
//! generators (`GCodeWriter.cpp:58-65,428-560,599-645,728-780,854-925,
//! 1155-1205,1288-1545`).

use super::pa_format::{
    axis_word, float_string, format_pa, format_precision2, is_approx, jerk_command, quantize,
};
use crate::GCodeFlavor;

const EPSILON: f64 = 1e-4;

#[derive(Clone, Debug)]
pub(crate) struct PaWriterConfig {
    pub flavor: GCodeFlavor,
    pub is_bbl: bool,
    pub use_relative_e: bool,
    pub high_precision: bool,
    pub comments: bool,
    pub travel_speed: f64,
    pub initial_layer_travel_speed: f64,
    pub travel_speed_z: f64,
    pub retraction_length: f64,
    pub retract_restart_extra: f64,
    pub retraction_speed: f64,
    pub deretraction_speed: f64,
    pub use_firmware_retraction: bool,
    pub accel_to_decel_enable: bool,
    pub accel_to_decel_factor: f64,
    pub max_acceleration: Option<u32>,
    pub max_jerk_x: f64,
    pub max_jerk_y: f64,
    pub max_jerk_z: f64,
    pub max_jerk_e: f64,
}

impl Default for PaWriterConfig {
    fn default() -> Self {
        Self {
            flavor: GCodeFlavor::MarlinLegacy,
            is_bbl: false,
            use_relative_e: true,
            high_precision: false,
            comments: true,
            travel_speed: 120.0,
            initial_layer_travel_speed: 120.0,
            travel_speed_z: 0.0,
            retraction_length: 0.8,
            retract_restart_extra: 0.0,
            retraction_speed: 35.0,
            deretraction_speed: 35.0,
            use_firmware_retraction: false,
            accel_to_decel_enable: false,
            accel_to_decel_factor: 50.0,
            max_acceleration: None,
            max_jerk_x: 0.0,
            max_jerk_y: 0.0,
            max_jerk_z: 0.0,
            max_jerk_e: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PaWriter {
    pub config: PaWriterConfig,
    pub pos: [f64; 3],
    pub e: f64,
    pub filament_used: f64,
    retracted: f64,
    restart_extra: f64,
    last_acceleration: u32,
    last_jerk: f64,
    e_carry: f64,
    pub is_first_layer: bool,
    pub xy_offset: [f64; 2],
}

impl PaWriter {
    pub(crate) fn new(config: PaWriterConfig, xy_offset: [f64; 2]) -> Self {
        Self {
            config,
            pos: [0.0; 3],
            e: 0.0,
            filament_used: 0.0,
            retracted: 0.0,
            restart_extra: 0.0,
            last_acceleration: 0,
            last_jerk: 0.0,
            e_carry: 0.0,
            is_first_layer: true,
            xy_offset,
        }
    }

    fn axis_digits(&self) -> usize {
        usize::from(self.config.high_precision) + 3
    }

    fn e_digits(&self) -> usize {
        usize::from(self.config.high_precision) + 5
    }

    fn extrude_e(&mut self, de: f64) {
        if self.config.use_relative_e {
            self.e = 0.0;
        }
        self.e += de;
        self.filament_used += de;
    }

    fn e_to_emit(&mut self, extra: f64) -> f64 {
        let e = self.e + extra;
        if !self.config.use_relative_e || !self.config.high_precision {
            return e;
        }
        let carried = e + self.e_carry;
        let emitted = quantize(carried, 6);
        self.e_carry = carried - emitted;
        emitted
    }

    fn emit_comment(&self, comment: &str) -> String {
        if !self.config.comments || comment.is_empty() {
            String::new()
        } else {
            format!(" ; {comment}")
        }
    }

    pub(crate) fn set_speed(&mut self, f: f64) -> String {
        format!("G1{}\n", axis_word('F', f, 3))
    }

    pub(crate) fn set_pressure_advance(&self, pa: f64, head: Option<i32>) -> String {
        if pa < 0.0 {
            return String::new();
        }
        let value = format_pa(pa);
        match self.config.flavor {
            _ if self.config.is_bbl => {
                format!("M900 K{value} L1000 M10 ; Override pressure advance value\n")
            }
            GCodeFlavor::Klipper => {
                let extruder = match head {
                    None => String::new(),
                    Some(0) => " EXTRUDER=extruder".to_owned(),
                    Some(head) => format!(" EXTRUDER=extruder{head}"),
                };
                format!(
                    "SET_PRESSURE_ADVANCE ADVANCE={value}{extruder} ; Override pressure advance value\n"
                )
            }
            GCodeFlavor::RepRapFirmware => {
                let head = head.unwrap_or(0);
                format!("M572 D{head} S{value}; Override pressure advance value\n")
            }
            GCodeFlavor::MarlinFirmware if let Some(head) = head => {
                format!("M900 K{value} T{head}; Override pressure advance value\n")
            }
            GCodeFlavor::Repetier => {
                format!("M233 X{value} Y{value} ; Override pressure advance value\n")
            }
            _ => format!("M900 K{value}; Override pressure advance value\n"),
        }
    }

    pub(crate) fn set_print_acceleration(&mut self, acceleration: u32) -> String {
        let mut acceleration = acceleration;
        if let Some(max) = self.config.max_acceleration
            && max > 0
            && acceleration > max
        {
            acceleration = max;
        }
        if acceleration == 0 || acceleration == self.last_acceleration {
            return String::new();
        }
        self.last_acceleration = acceleration;
        let value = acceleration.to_string();
        let klipper_extra = if self.config.accel_to_decel_enable {
            let factor = self.config.accel_to_decel_factor;
            let comment = if self.config.comments {
                " ; adjust ACCEL_TO_DECEL"
            } else {
                ""
            };
            format!(
                " ACCEL_TO_DECEL={} MINIMUM_CRUISE_RATIO={}{comment}",
                float_string(acceleration as f64 * factor / 100.0),
                float_string(1.0 - factor / 100.0)
            )
        } else {
            String::new()
        };
        let mut gcode = String::new();
        match self.config.flavor {
            GCodeFlavor::Repetier => {
                gcode.push_str("M201 X");
                gcode.push_str(&value);
                gcode.push_str(" Y");
                gcode.push_str(&value);
            }
            GCodeFlavor::RepRapFirmware | GCodeFlavor::MarlinFirmware => {
                gcode.push_str("M204 P");
                gcode.push_str(&value);
            }
            GCodeFlavor::Klipper => {
                gcode.push_str("SET_VELOCITY_LIMIT ACCEL=");
                gcode.push_str(&value);
                gcode.push_str(&klipper_extra);
            }
            _ => {
                gcode.push_str("M204 S");
                gcode.push_str(&value);
            }
        }
        if self.config.comments {
            gcode.push_str(" ; adjust acceleration");
        }
        gcode.push('\n');
        gcode
    }

    pub(crate) fn set_jerk_xy(&mut self, jerk: f64) -> String {
        if jerk < 0.01 || is_approx(jerk, self.last_jerk) {
            return String::new();
        }
        self.last_jerk = jerk;
        let mut gcode = jerk_command(
            self.config.flavor,
            jerk,
            self.config.max_jerk_x,
            self.config.max_jerk_y,
        );
        if self.config.is_bbl {
            gcode.push_str(&format!(
                " Z{} E{}",
                format_precision2(self.config.max_jerk_z),
                format_precision2(self.config.max_jerk_e)
            ));
        }
        if self.config.comments {
            gcode.push_str(" ; adjust jerk");
        }
        gcode.push('\n');
        gcode
    }

    pub(crate) fn reset_e(&mut self, force: bool) -> String {
        if self.e == 0.0 && !force {
            return String::new();
        }
        self.e = 0.0;
        if self.config.use_relative_e {
            String::new()
        } else {
            if self.config.comments {
                "G92 E0 ; reset extrusion distance\n".to_owned()
            } else {
                "G92 E0\n".to_owned()
            }
        }
    }

    pub(crate) fn travel_to_xy(&mut self, point: [f64; 2], comment: &str) -> String {
        self.pos[0] = point[0];
        self.pos[1] = point[1];
        let on_plate = [point[0] - self.xy_offset[0], point[1] - self.xy_offset[1]];
        let speed = if self.is_first_layer {
            self.config.initial_layer_travel_speed
        } else {
            self.config.travel_speed
        };
        format!(
            "G1{}{}{}{}\n",
            axis_word('X', on_plate[0], self.axis_digits()),
            axis_word('Y', on_plate[1], self.axis_digits()),
            axis_word('F', speed * 60.0, 3),
            self.emit_comment(comment)
        )
    }

    pub(crate) fn travel_to_z(&mut self, z: f64, comment: &str) -> String {
        if (self.pos[2] - z).abs() < EPSILON {
            return String::new();
        }
        self.pos[2] = z;
        let mut speed = self.config.travel_speed_z;
        if speed == 0.0 {
            speed = if self.is_first_layer {
                self.config.initial_layer_travel_speed
            } else {
                self.config.travel_speed
            };
        }
        format!(
            "G1{}{}{}\n",
            axis_word('Z', z, self.axis_digits()),
            axis_word('F', speed * 60.0, 3),
            self.emit_comment(comment)
        )
    }

    pub(crate) fn extrude_to_xy(&mut self, point: [f64; 2], de: f64, comment: &str) -> String {
        self.pos[0] = point[0];
        self.pos[1] = point[1];
        let force_no_extrusion = de.abs() <= f64::EPSILON;
        if !force_no_extrusion {
            self.extrude_e(de);
        }
        let on_plate = [point[0] - self.xy_offset[0], point[1] - self.xy_offset[1]];
        let mut gcode = format!(
            "G1{}{}",
            axis_word('X', on_plate[0], self.axis_digits()),
            axis_word('Y', on_plate[1], self.axis_digits())
        );
        if !force_no_extrusion {
            let e = self.e_to_emit(0.0);
            gcode.push_str(&axis_word('E', e, self.e_digits()));
        }
        gcode.push_str(&self.emit_comment(comment));
        gcode.push('\n');
        gcode
    }

    pub(crate) fn retract(&mut self) -> String {
        let length = if self.config.use_firmware_retraction {
            1.0
        } else {
            self.config.retraction_length
        };
        let restart = if self.config.use_firmware_retraction {
            1.0
        } else {
            self.config.retract_restart_extra
        };
        if self.config.use_relative_e {
            self.e = 0.0;
        }
        let to_retract = (length - self.retracted).max(0.0);
        if to_retract > 0.0 {
            self.e -= to_retract;
            self.retracted += to_retract;
        }
        if length > EPSILON {
            self.restart_extra = restart;
        }
        if to_retract <= 0.0 {
            return String::new();
        }
        if self.config.use_firmware_retraction {
            return if self.config.flavor == GCodeFlavor::Machinekit {
                "G22 ; retract\n".to_owned()
            } else {
                "G10 ; retract\n".to_owned()
            };
        }
        let e = self.e_to_emit(0.0);
        let speed = (self.config.retraction_speed + 0.5).floor();
        format!(
            "G1{}{}{}\n",
            axis_word('E', e, self.e_digits()),
            axis_word('F', speed * 60.0, 3),
            self.emit_comment("retract")
        )
    }

    pub(crate) fn unretract(&mut self) -> String {
        let de = self.retracted + self.restart_extra;
        if de <= 0.0 {
            return String::new();
        }
        self.extrude_e(de);
        self.retracted = 0.0;
        self.restart_extra = 0.0;
        if self.config.use_firmware_retraction {
            let mut gcode = String::from(if self.config.flavor == GCodeFlavor::Machinekit {
                "G23 ; unretract\n"
            } else {
                "G11 ; unretract\n"
            });
            gcode.push_str(&self.reset_e(false));
            return gcode;
        }
        let e = self.e_to_emit(0.0);
        let speed = if self.config.deretraction_speed > 0.0 {
            self.config.deretraction_speed
        } else {
            self.config.retraction_speed
        };
        let speed = (speed + 0.5).floor();
        format!(
            "G1{}{}{}\n",
            axis_word('E', e, self.e_digits()),
            axis_word('F', speed * 60.0, 3),
            self.emit_comment(" ; unretract")
        )
    }
}
