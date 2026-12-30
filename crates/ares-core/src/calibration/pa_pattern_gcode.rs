//! `CalibPressureAdvancePattern::generate_custom_gcodes` (`calib.cpp:650-824`).

use super::pa_digits::{PaGlyph, PaNumber, draw_number};
use super::pa_draw::{DigitMode, DrawBoxOptArgs, PaBox, PaDraw, PaLineStyle, PaMaterial, PaMove};
use super::pa_gcode::PaWriter;
use super::pa_pattern::{
    CORNER_ANGLE, GLYPH_PADDING_VERTICAL, NUM_LAYERS, PATTERN_SPACING, PaPatternConfig,
    WALL_SIDE_LENGTH,
};
use crate::gcode_processor::{CustomGCodeItem, CustomGCodeType};
use crate::{CustomGCodeInfo, CustomGCodeMode};

#[derive(Clone, Copy)]
struct PatternLayer {
    index: i32,
    layer_height: f64,
    zhop_height: f64,
    accel: f64,
}

#[derive(Clone, Copy)]
struct WallLine {
    layer_height: f64,
    speed: f64,
    material: PaMaterial,
}

#[derive(Clone, Copy)]
struct WallContext {
    j: i32,
    k: i32,
    index: i32,
    num_patterns: i32,
    zhop_height: f64,
    layer_height: f64,
}

struct WallMove<'a> {
    draw: &'a mut PaDraw,
    writer: &'a mut PaWriter,
    to_x: f64,
    initial: [f64; 2],
}

impl WallMove<'_> {
    fn move_hop(&mut self, comment: &str, zhop_height: f64, layer_height: f64) -> String {
        self.draw.move_to(
            self.writer,
            PaMove::hop(
                [self.to_x, self.initial[1]],
                comment,
                zhop_height,
                layer_height,
            ),
        )
    }
}

impl PaPatternConfig {
    /// The pattern generator keeps one writer across all objects of a plate
    /// (`Plater::_calib_pa_pattern_gen_gcode` reuses `model().calib_pa_pattern`);
    /// its last acceleration and jerk therefore carry from one object to the next.
    pub(crate) fn generate_custom_gcodes_from(
        &self,
        last_acceleration: u32,
        last_jerk: f64,
    ) -> (CustomGCodeInfo, u32, f64) {
        let mut draw = self.draw.clone();
        draw.mode = DigitMode::BottomToTop;
        let mut writer = PaWriter::new(self.writer.clone(), self.xy_offset);
        writer.last_acceleration = last_acceleration;
        writer.last_jerk = last_jerk;
        let material = PaMaterial {
            nozzle_diameter: self.nozzle_diameter,
            filament_diameter: self.filament_diameter,
            flow_ratio: self.filament_flow_ratio,
        };
        let mut gcode = String::from("; start pressure advance pattern for layer\n");
        let start = [self.starting_point[0], self.starting_point[1]];
        gcode += &draw.move_to(&mut writer, PaMove::xy(start, "Move to start XY position"));
        gcode += &writer.travel_to_z(
            self.height_first_layer() + self.z_offset,
            "Move to start Z position",
        );
        gcode += &writer.set_pressure_advance(self.start, None);
        let default_box = DrawBoxOptArgs::new(
            self.wall_loops,
            self.height_first_layer(),
            self.line_width_first_layer(),
            Self::speed_adjust(self.initial_layer_speed),
        );
        gcode += &self.role_tag("Outer wall");
        gcode += &draw.draw_box(
            &mut writer,
            PaBox {
                min_x: start[0],
                min_y: start[1],
                size_x: self.print_size_x(),
                size_y: self.frame_size_y(),
            },
            default_box,
            material,
        );
        let mut tab = default_box;
        tab.is_filled = true;
        tab.num_perimeters = self.wall_loops;
        gcode += &self.role_tag("Bottom surface");
        gcode += &draw.draw_box(
            &mut writer,
            PaBox {
                min_x: start[0],
                min_y: start[1] + self.frame_size_y() + self.line_spacing_first_layer(),
                size_x: self.print_size_x(),
                size_y: self.max_numbering_height()
                    + self.line_spacing_first_layer()
                    + GLYPH_PADDING_VERTICAL * 2.0,
            },
            tab,
            material,
        );
        let mut items = Vec::new();
        gcode += &self.role_tag("Outer wall");
        for index in 0..NUM_LAYERS {
            let layer_height =
                self.height_first_layer() + self.z_offset + f64::from(index) * self.height_layer();
            let zhop_height = layer_height + self.z_hop;
            if index > 0 {
                gcode.push_str("; end pressure advance pattern for layer\n");
                items.push(self.custom_item(
                    self.height_first_layer() + f64::from(index - 1) * self.height_layer(),
                    std::mem::take(&mut gcode),
                ));
                gcode.push_str("; start pressure advance pattern for layer\n");
                gcode += &writer.travel_to_z(layer_height, "Move to layer height");
                gcode += &writer.reset_e(false);
            }
            if index == 1 {
                let number_e_per_mm = PaDraw::e_per_mm(
                    self.line_width(),
                    self.height_layer(),
                    self.nozzle_diameter,
                    self.filament_diameter,
                    self.filament_flow_ratio,
                );
                gcode += &self.draw_numbering(&mut draw, &mut writer, start, number_e_per_mm);
            }
            gcode += &self.draw_pattern_layer(
                &mut draw,
                &mut writer,
                material,
                PatternLayer {
                    index,
                    layer_height,
                    zhop_height,
                    accel: self.outer_wall_acceleration,
                },
            );
        }
        gcode += &writer.reset_e(false);
        gcode += &writer.set_pressure_advance(self.start, None);
        gcode.push_str("; end pressure advance pattern for layer\n");
        items.push(self.custom_item(self.max_layer_z(), gcode));
        (
            CustomGCodeInfo {
                mode: CustomGCodeMode::SingleExtruder,
                gcodes: items,
            },
            writer.last_acceleration,
            writer.last_jerk,
        )
    }

    fn custom_item(&self, print_z: f64, extra: String) -> CustomGCodeItem {
        CustomGCodeItem {
            print_z,
            kind: CustomGCodeType::Custom,
            raw_kind: CustomGCodeType::Custom.number(),
            extruder: 0,
            color: String::new(),
            extra,
        }
    }

    fn draw_numbering(
        &self,
        draw: &mut PaDraw,
        writer: &mut PaWriter,
        start: [f64; 2],
        number_e_per_mm: f64,
    ) -> String {
        let mut gcode = writer.set_pressure_advance(self.start, None);
        gcode += &self.role_tag("Outer wall");
        draw.number_len = self.max_numbering_length();
        let glyph = PaGlyph {
            line_width: self.line_width(),
            e_per_mm: number_e_per_mm,
        };
        let y = start[1] + self.frame_size_y() + GLYPH_PADDING_VERTICAL + self.line_width();
        let num_patterns = self.num_patterns();
        let mut j = 0;
        while j < num_patterns {
            gcode += &draw_number(
                draw,
                writer,
                [self.glyph_start_x(j), y],
                self.start + f64::from(j) * self.step,
                PaNumber {
                    glyph,
                    speed: self.initial_layer_speed,
                },
            );
            j += 2;
        }
        for (line_num, value) in [
            (num_patterns + 2, self.flow_val()),
            (num_patterns + 4, self.outer_wall_acceleration),
        ] {
            gcode += &draw_number(
                draw,
                writer,
                [self.glyph_start_x(line_num), y],
                value,
                PaNumber {
                    glyph,
                    speed: self.initial_layer_speed,
                },
            );
        }
        gcode
    }

    fn draw_pattern_layer(
        &self,
        draw: &mut PaDraw,
        writer: &mut PaWriter,
        material: PaMaterial,
        layer: PatternLayer,
    ) -> String {
        let PatternLayer {
            index,
            layer_height,
            zhop_height,
            accel,
        } = layer;
        let start = [self.starting_point[0], self.starting_point[1]];
        let mut to_x = start[0] + self.pattern_shift();
        let mut to_y = start[1];
        let mut side_length = WALL_SIDE_LENGTH;
        let mut gcode = String::new();
        if index == 0 {
            let shrink = (self.line_spacing_first_layer() * f64::from(self.wall_loops - 1)
                + self.line_width_first_layer() * (1.0 - draw.encroachment))
                / (CORNER_ANGLE / 2.0).to_radians().sin();
            side_length = WALL_SIDE_LENGTH - shrink;
            to_x += shrink * (90.0_f64.to_radians() - (CORNER_ANGLE / 2.0).to_radians()).sin();
            to_y += self.line_spacing_first_layer() * f64::from(self.wall_loops - 1)
                + self.line_width_first_layer() * (1.0 - draw.encroachment);
        } else {
            gcode += &writer.set_print_acceleration((accel as i32 - 1).max(1) as u32);
            gcode += &draw.move_to(
                writer,
                PaMove::hop(start, "Move to starting point", zhop_height, layer_height),
            );
            let trick_speed = Self::speed_adjust((self.outer_wall_speed as i32 - 1).max(1) as f64);
            gcode += &draw.draw_line(
                writer,
                [start[0], start[1] + self.frame_size_y()],
                PaLineStyle {
                    line_width: self.line_width(),
                    layer_height: self.height_layer(),
                    speed: trick_speed,
                    comment: "Accel/flow trick line",
                    e_per_mm: 0.0,
                },
                material,
            );
            gcode += &writer.set_print_acceleration(accel as u32);
        }
        let initial_x = to_x;
        let initial_y = to_y;
        gcode += &draw.move_to(
            writer,
            PaMove::hop(
                [to_x, to_y],
                "Move to pattern start",
                zhop_height,
                layer_height,
            ),
        );
        let line_height = if index == 0 {
            self.height_first_layer()
        } else {
            self.height_layer()
        };
        let line_speed = if index == 0 {
            Self::speed_adjust(self.initial_layer_speed)
        } else {
            Self::speed_adjust(self.outer_wall_speed)
        };
        let num_patterns = self.num_patterns();
        for j in 0..num_patterns {
            gcode += &writer.set_pressure_advance(self.start + f64::from(j) * self.step, None);
            gcode += &self.role_tag("Outer wall");
            for k in 0..self.wall_loops {
                let angle = (CORNER_ANGLE / 2.0).to_radians();
                to_x += angle.cos() * side_length;
                to_y += angle.sin() * side_length;
                gcode += &self.wall_line(
                    draw,
                    writer,
                    [to_x, to_y],
                    WallLine {
                        layer_height: line_height,
                        speed: line_speed,
                        material,
                    },
                );
                to_x -= angle.cos() * side_length;
                to_y += angle.sin() * side_length;
                gcode += &self.wall_line(
                    draw,
                    writer,
                    [to_x, to_y],
                    WallLine {
                        layer_height: line_height,
                        speed: line_speed,
                        material,
                    },
                );
                to_y = initial_y;
                let mut cursor = WallMove {
                    draw,
                    writer,
                    to_x,
                    initial: [initial_x, initial_y],
                };
                gcode += &self.next_wall_move(
                    &mut cursor,
                    WallContext {
                        j,
                        k,
                        index,
                        num_patterns,
                        zhop_height,
                        layer_height,
                    },
                );
                to_x = cursor.to_x;
            }
        }
        gcode
    }

    fn wall_line(
        &self,
        draw: &mut PaDraw,
        writer: &mut PaWriter,
        to: [f64; 2],
        style: WallLine,
    ) -> String {
        draw.draw_line(
            writer,
            to,
            PaLineStyle {
                line_width: self.line_width(),
                layer_height: style.layer_height,
                speed: style.speed,
                comment: "Print pattern wall",
                e_per_mm: 0.0,
            },
            style.material,
        )
    }

    fn next_wall_move(&self, cursor: &mut WallMove<'_>, ctx: WallContext) -> String {
        let WallContext {
            j,
            k,
            index,
            num_patterns,
            zhop_height,
            layer_height,
        } = ctx;
        if k != self.wall_loops - 1 {
            cursor.to_x += self.line_spacing_angle();
            return cursor.move_hop("Move to start next pattern wall", zhop_height, layer_height);
        }
        if j != num_patterns - 1 {
            cursor.to_x += PATTERN_SPACING + self.line_width();
            return cursor.move_hop("Move to next pattern", zhop_height, layer_height);
        }
        if index != NUM_LAYERS - 1 {
            cursor.to_x = cursor.initial[0];
            let mut gcode =
                cursor.move_hop("Move back to start position", zhop_height, layer_height);
            gcode += &cursor.writer.reset_e(false);
            return gcode;
        }
        String::new()
    }
}
