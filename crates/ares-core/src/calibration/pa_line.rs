//! `CalibPressureAdvanceLine` (`calib.cpp:476-619`).

use super::pa_digits::{PaGlyph, PaNumber};
use super::pa_draw::{DrawBoxOptArgs, PaBox, PaDraw, PaMaterial, PaMove};
use super::pa_gcode::PaWriter;

const SPACE_Y: f64 = 3.5;
const LENGTH_SHORT: f64 = 20.0;

#[derive(Clone, Debug)]
pub(crate) struct PaLineEnvironment {
    pub bed_points: Vec<[f64; 2]>,
    pub bbl_tags: bool,
    pub draw_numbers: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct PaLineMaterial {
    pub print_flow_ratio: f64,
    pub filament_diameter: f64,
    pub filament_flow_ratio: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct PaLineRun {
    pub start_pa: f64,
    pub step_pa: f64,
    pub count: i32,
}

#[derive(Clone, Copy)]
struct PaLineLayout {
    start_x: f64,
    start_y: f64,
    long_length: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct PaLineConfig {
    pub nozzle_diameter: f64,
    pub line_width: f64,
    pub number_line_width: f64,
    pub layer_height: f64,
    pub z_offset: f64,
    pub print_flow_ratio: f64,
    pub filament_diameter: f64,
    pub filament_flow_ratio: f64,
    pub bed_points: Vec<[f64; 2]>,
    pub bbl_tags: bool,
    pub draw_numbers: bool,
    pub fast_speed: f64,
    pub slow_speed: f64,
}

impl PaLineConfig {
    pub(crate) fn new(
        nozzle_diameter: f64,
        layer_height: f64,
        z_offset: f64,
        material: PaLineMaterial,
        environment: PaLineEnvironment,
    ) -> Self {
        let line_width = if nozzle_diameter < 0.51 {
            nozzle_diameter * 1.5
        } else {
            nozzle_diameter * 1.05
        };
        Self {
            nozzle_diameter,
            line_width,
            number_line_width: nozzle_diameter,
            layer_height,
            z_offset,
            print_flow_ratio: material.print_flow_ratio,
            filament_diameter: material.filament_diameter,
            filament_flow_ratio: material.filament_flow_ratio,
            bed_points: environment.bed_points,
            bbl_tags: environment.bbl_tags,
            draw_numbers: environment.draw_numbers,
            fast_speed: 100.0,
            slow_speed: 20.0,
        }
    }

    fn flow_ratio(&self) -> f64 {
        self.print_flow_ratio * self.filament_flow_ratio
    }

    fn bed_extents(&self) -> ([f64; 2], [f64; 2]) {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in &self.bed_points {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        if !min[0].is_finite() {
            return ([0.0, 0.0], [200.0, 200.0]);
        }
        if self.bed_points.len() > 4 {
            let factor = std::f64::consts::FRAC_1_SQRT_2;
            let center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
            for axis in 0..2 {
                min[axis] = center[axis] + (min[axis] - center[axis]) * factor;
                max[axis] = center[axis] + (max[axis] - center[axis]) * factor;
            }
        }
        (min, max)
    }

    fn long_length(&self, bed_width: f64) -> f64 {
        40.0 + (bed_width - 120.0).min(0.0)
    }

    pub(crate) fn print_extents(&self) -> ([f64; 2], [f64; 2]) {
        let (min, max) = self.bed_extents();
        let width = max[0] - min[0];
        let line_long = self.long_length(width);
        let total = LENGTH_SHORT * 2.0 + line_long;
        let start_x = min[0] + (width - 2.0 * LENGTH_SHORT - line_long - 20.0) / 2.0;
        let box_width = if self.draw_numbers {
            (2.0 + 1.0) * 8.0
        } else {
            0.0
        };
        (
            [start_x, min[1]],
            [start_x + total + self.line_width + box_width, max[1]],
        )
    }

    pub(crate) fn generate_test(
        &self,
        writer: &mut PaWriter,
        draw: &mut PaDraw,
        run: PaLineRun,
    ) -> String {
        let (min, max) = self.bed_extents();
        let width = max[0] - min[0];
        let height = max[1] - min[1];
        let count = run.count.min(((height - 10.0) / SPACE_Y) as i32).max(0);
        let long_length = self.long_length(width);
        let start_x = min[0] + (width - LENGTH_SHORT * 2.0 - long_length - 20.0) / 2.0;
        let start_y = min[1] + (height - f64::from(count) * SPACE_Y) / 2.0;
        self.print_pa_lines(
            writer,
            draw,
            PaLineLayout {
                start_x,
                start_y,
                long_length,
            },
            PaLineRun { count, ..run },
        )
    }

    fn print_pa_lines(
        &self,
        writer: &mut PaWriter,
        draw: &mut PaDraw,
        layout: PaLineLayout,
        run: PaLineRun,
    ) -> String {
        let PaLineLayout {
            start_x,
            start_y,
            long_length,
        } = layout;
        let PaLineRun {
            start_pa,
            step_pa,
            count: num,
        } = run;
        let ratio = self.flow_ratio();
        let e_per_mm = line_e_per_mm(
            self.line_width,
            self.layer_height,
            self.filament_diameter,
            self.print_flow_ratio,
            self.filament_flow_ratio,
        );
        let number_e_per_mm = line_e_per_mm(
            self.number_line_width,
            self.layer_height,
            self.filament_diameter,
            self.print_flow_ratio,
            self.filament_flow_ratio,
        );
        let fast = PaDraw::speed_adjust(self.fast_speed);
        let slow = PaDraw::speed_adjust(self.slow_speed);
        let mut gcode = String::new();
        let height = self.layer_height + self.z_offset;
        gcode += &writer.travel_to_z(height, "");
        gcode += &height_line(self.bbl_tags, height);
        let y_pos = start_y;
        gcode += &format!(
            ";{}Custom\n",
            if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
        );
        gcode += &writer.set_pressure_advance(0.0, None);
        let prime_x = start_x;
        gcode += &draw.move_to(
            writer,
            PaMove::xy([prime_x, y_pos + f64::from(num) * SPACE_Y], ""),
        );
        gcode += &writer.set_speed(slow);
        gcode += &writer.extrude_to_xy(
            [prime_x, y_pos],
            e_per_mm * SPACE_Y * f64::from(num) * 1.2,
            "",
        );
        for i in 0..num {
            let y = y_pos + f64::from(i) * SPACE_Y;
            gcode += &writer.set_pressure_advance(start_pa + f64::from(i) * step_pa, None);
            gcode += &draw.move_to(writer, PaMove::xy([start_x, y], ""));
            gcode += &format!(
                ";{}Custom\n",
                if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
            );
            gcode += &writer.set_speed(slow);
            gcode +=
                &writer.extrude_to_xy([start_x + LENGTH_SHORT, y], e_per_mm * LENGTH_SHORT, "");
            gcode += &format!(
                ";{}Outer wall\n",
                if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
            );
            gcode += &writer.set_speed(fast);
            gcode += &writer.extrude_to_xy(
                [start_x + LENGTH_SHORT + long_length, y],
                e_per_mm * long_length,
                "",
            );
            gcode += &format!(
                ";{}Custom\n",
                if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
            );
            gcode += &writer.set_speed(slow);
            gcode += &writer.extrude_to_xy(
                [start_x + LENGTH_SHORT + long_length + LENGTH_SHORT, y],
                e_per_mm * LENGTH_SHORT,
                "",
            );
            if i == 0 {
                gcode += &writer.set_pressure_advance(0.0, None);
                gcode += &writer.extrude_to_xy(
                    [
                        start_x + LENGTH_SHORT + long_length + LENGTH_SHORT,
                        y_pos + f64::from(num) * SPACE_Y,
                    ],
                    e_per_mm * SPACE_Y * f64::from(num) * 1.2,
                    "",
                );
            }
        }
        gcode += &writer.set_pressure_advance(0.0, None);
        if self.draw_numbers {
            let box_start_x = start_x + LENGTH_SHORT + long_length + LENGTH_SHORT + self.line_width;
            let mut opt = DrawBoxOptArgs::new(2, self.layer_height, self.line_width, fast);
            opt.is_filled = true;
            opt.e_per_mm = e_per_mm;
            gcode += &format!(
                ";{}Bottom surface\n",
                if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
            );
            gcode += &draw.draw_box(
                writer,
                PaBox {
                    min_x: box_start_x,
                    min_y: start_y - SPACE_Y,
                    size_x: draw.number_spacing() * 8.0,
                    size_y: f64::from(num + 1) * SPACE_Y,
                },
                opt,
                PaMaterial {
                    nozzle_diameter: self.nozzle_diameter,
                    filament_diameter: self.filament_diameter,
                    flow_ratio: ratio,
                },
            );
            gcode += &format!(
                ";{}\n",
                if self.bbl_tags {
                    " CHANGE_LAYER"
                } else {
                    "LAYER_CHANGE"
                }
            );
            gcode += &height_line(self.bbl_tags, self.layer_height * 2.0 + self.z_offset);
            gcode += &format!(
                ";{}Top surface\n",
                if self.bbl_tags { " FEATURE: " } else { "TYPE:" }
            );
            gcode += &writer.travel_to_z(self.layer_height * 2.0 + self.z_offset, "");
            let mut i = 0;
            while i < num {
                gcode += &super::pa_digits::draw_number(
                    draw,
                    writer,
                    [
                        box_start_x + 3.0 + self.line_width,
                        y_pos + f64::from(i) * SPACE_Y + SPACE_Y / 2.0,
                    ],
                    start_pa + f64::from(i) * step_pa,
                    PaNumber {
                        glyph: PaGlyph {
                            line_width: self.number_line_width,
                            e_per_mm: number_e_per_mm,
                        },
                        speed: 3600.0,
                    },
                );
                i += 2;
            }
        }
        gcode
    }
}

fn height_line(bbl: bool, value: f64) -> String {
    if bbl {
        format!("; LAYER_HEIGHT: {}\n", format_number(value))
    } else {
        format!(";HEIGHT:{}\n", format_number(value))
    }
}

fn format_number(value: f64) -> String {
    format!("{value}")
}

/// `CalibPressureAdvance::find_optimal_PA_speed` (`calib.cpp:31-57`).
pub(crate) fn find_optimal_pa_speed(
    line_width: f64,
    layer_height: f64,
    nozzle_diameter: f64,
    filament_max_volumetric_speed: f64,
    outer_wall_speed: Option<f64>,
) -> f64 {
    let width = if line_width <= 0.0 {
        1.125 * nozzle_diameter
    } else {
        line_width
    };
    let volume = flow_volume(width, layer_height);
    let cap = if volume > 0.0 {
        filament_max_volumetric_speed / volume
    } else {
        0.0
    };
    let speed = 100.0_f64.max(outer_wall_speed.unwrap_or(0.0)).min(cap);
    speed.floor()
}

pub(crate) fn flow_volume(line_width: f64, layer_height: f64) -> f64 {
    let width = line_width as f32;
    let height = layer_height as f32;
    let factor = 1.0 - 0.25 * std::f64::consts::PI;
    f64::from((f64::from(height) * (f64::from(width) - f64::from(height) * factor)) as f32)
}

pub(crate) fn line_e_per_mm(
    line_width: f64,
    layer_height: f64,
    filament_diameter: f64,
    print_flow_ratio: f64,
    filament_flow_ratio: f64,
) -> f64 {
    let flow = flow_volume(line_width, layer_height);
    let cross_section = filament_diameter * filament_diameter * 0.25 * std::f64::consts::PI;
    flow * print_flow_ratio * (filament_flow_ratio / cross_section)
}
