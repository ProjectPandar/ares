//! Box and infill drawing for the pressure-advance calibration patterns
//! (`calib.cpp:332-475`).

use super::pa_draw::{DrawBoxOptArgs, PaBox, PaDraw, PaLineStyle, PaMaterial, PaMove};
use super::pa_gcode::PaWriter;

struct Fill<'a> {
    draw: &'a mut PaDraw,
    writer: &'a mut PaWriter,
    opt: DrawBoxOptArgs,
    material: PaMaterial,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    spacing_45: f64,
    x_count: i32,
    y_count: i32,
    x_remainder: f64,
    y_remainder: f64,
    x: f64,
    y: f64,
}

impl Fill<'_> {
    fn line(&mut self, pt: [f64; 2], comment: &str) -> String {
        self.draw.draw_line(
            self.writer,
            pt,
            PaLineStyle {
                line_width: self.opt.line_width,
                layer_height: self.opt.height,
                speed: self.opt.speed,
                comment,
                e_per_mm: self.opt.e_per_mm,
            },
            self.material,
        )
    }

    fn move_xy(&mut self, pt: [f64; 2], comment: &str) -> String {
        self.draw.move_to(self.writer, PaMove::xy(pt, comment))
    }

    fn step(&mut self, i: i32) -> String {
        if i < self.x_count.min(self.y_count) {
            return self.step_inside(i);
        }
        if i < self.x_count.max(self.y_count) {
            return self.step_edge(i);
        }
        self.step_corner(i)
    }

    fn step_inside(&mut self, i: i32) -> String {
        if i % 2 == 0 {
            self.x += self.spacing_45;
            self.y = self.y_min;
            let mut gcode = self.move_xy([self.x, self.y], "Fill: Step right");
            self.y += self.x - self.x_min;
            self.x = self.x_min;
            gcode += &self.line([self.x, self.y], "Fill: Print up/left");
            gcode
        } else {
            self.y += self.spacing_45;
            self.x = self.x_min;
            let mut gcode = self.move_xy([self.x, self.y], "Fill: Step up");
            self.x += self.y - self.y_min;
            self.y = self.y_min;
            gcode += &self.line([self.x, self.y], "Fill: Print down/right");
            gcode
        }
    }

    fn step_edge(&mut self, i: i32) -> String {
        if self.x_count > self.y_count {
            return self.step_wide(i);
        }
        self.step_tall(i)
    }

    fn step_wide(&mut self, i: i32) -> String {
        if i % 2 == 0 {
            self.x += self.spacing_45;
            self.y = self.y_min;
            let mut gcode = self.move_xy([self.x, self.y], "Fill: Step right");
            self.x -= self.y_max - self.y_min;
            self.y = self.y_max;
            gcode += &self.line([self.x, self.y], "Fill: Print up/left");
            return gcode;
        }
        if i == self.y_count {
            self.x += self.spacing_45 - self.y_remainder;
            self.y_remainder = 0.0;
        } else {
            self.x += self.spacing_45;
        }
        self.y = self.y_max;
        let mut gcode = self.move_xy([self.x, self.y], "Fill: Step right");
        self.x += self.y_max - self.y_min;
        self.y = self.y_min;
        gcode += &self.line([self.x, self.y], "Fill: Print down/right");
        gcode
    }

    fn step_tall(&mut self, i: i32) -> String {
        if i % 2 == 0 {
            self.x = self.x_max;
            if i == self.x_count {
                self.y += self.spacing_45 - self.x_remainder;
                self.x_remainder = 0.0;
            } else {
                self.y += self.spacing_45;
            }
            let mut gcode = self.move_xy([self.x, self.y], "Fill: Step up");
            self.x = self.x_min;
            self.y += self.x_max - self.x_min;
            gcode += &self.line([self.x, self.y], "Fill: Print up/left");
            return gcode;
        }
        self.x = self.x_min;
        self.y += self.spacing_45;
        let mut gcode = self.move_xy([self.x, self.y], "Fill: Step up");
        self.x = self.x_max;
        self.y -= self.x_max - self.x_min;
        gcode += &self.line([self.x, self.y], "Fill: Print down/right");
        gcode
    }

    fn step_corner(&mut self, i: i32) -> String {
        if i % 2 == 0 {
            self.x = self.x_max;
            if i == self.x_count {
                self.y += self.spacing_45 - self.x_remainder;
            } else {
                self.y += self.spacing_45;
            }
            let mut gcode = self.move_xy([self.x, self.y], "Fill: Step up");
            self.x -= self.y_max - self.y;
            self.y = self.y_max;
            gcode += &self.line([self.x, self.y], "Fill: Print up/left");
            return gcode;
        }
        if i == self.y_count {
            self.x += self.spacing_45 - self.y_remainder;
        } else {
            self.x += self.spacing_45;
        }
        self.y = self.y_max;
        let mut gcode = self.move_xy([self.x, self.y], "Fill: Step right");
        self.y -= self.x_max - self.x;
        self.x = self.x_max;
        gcode += &self.line([self.x, self.y], "Fill: Print down/right");
        gcode
    }
}

impl PaDraw {
    pub(crate) fn draw_box(
        &mut self,
        writer: &mut PaWriter,
        geometry: PaBox,
        mut opt: DrawBoxOptArgs,
        material: PaMaterial,
    ) -> String {
        let PaBox {
            min_x,
            min_y,
            size_x,
            size_y,
        } = geometry;
        let mut gcode = String::new();
        let mut x = min_x;
        let mut y = min_y;
        let max_x = min_x + size_x;
        let max_y = min_y + size_y;
        let spacing = opt.line_width - opt.height * (1.0 - std::f64::consts::PI / 4.0);
        let sin45 = (45.0_f64).to_radians().sin();
        let max_perimeters = (size_x * sin45 / (spacing / sin45))
            .floor()
            .min((size_y * sin45 / (spacing / sin45)).floor()) as i32;
        opt.num_perimeters = opt.num_perimeters.min(max_perimeters);
        gcode.push_str(&self.move_to(writer, PaMove::xy([min_x, min_y], "Move to box start")));
        let style = |comment| PaLineStyle {
            line_width: opt.line_width,
            layer_height: opt.height,
            speed: opt.speed,
            comment,
            e_per_mm: opt.e_per_mm,
        };
        for i in 0..opt.num_perimeters {
            if i != 0 {
                x += spacing;
                y += spacing;
                gcode.push_str(&self.move_to(
                    writer,
                    PaMove::xy([x, y], "Step inwards to print next perimeter"),
                ));
            }
            y += size_y - f64::from(i) * spacing * 2.0;
            gcode.push_str(&self.draw_line(writer, [x, y], style("Draw perimeter (up)"), material));
            x += size_x - f64::from(i) * spacing * 2.0;
            gcode.push_str(&self.draw_line(
                writer,
                [x, y],
                style("Draw perimeter (right)"),
                material,
            ));
            y -= size_y - f64::from(i) * spacing * 2.0;
            gcode.push_str(&self.draw_line(
                writer,
                [x, y],
                style("Draw perimeter (down)"),
                material,
            ));
            x -= size_x - f64::from(i) * spacing * 2.0;
            gcode.push_str(&self.draw_line(
                writer,
                [x, y],
                style("Draw perimeter (left)"),
                material,
            ));
        }
        if !opt.is_filled {
            return gcode;
        }
        let spacing_45 = spacing / sin45;
        let bound_modifier = spacing * f64::from(opt.num_perimeters - 1)
            + opt.line_width * (1.0 - self.encroachment);
        let x_min = min_x + bound_modifier;
        let x_max = max_x - bound_modifier;
        let y_min = min_y + bound_modifier;
        let y_max = max_y - bound_modifier;
        let x_count = ((x_max - x_min) / spacing_45).floor() as i32;
        let y_count = ((y_max - y_min) / spacing_45).floor() as i32;
        let x_remainder = (x_max - x_min) % spacing_45;
        let y_remainder = (y_max - y_min) % spacing_45;
        gcode.push_str(&self.move_to(writer, PaMove::xy([x_min, y_min], "Move to fill start")));
        let mut fill = Fill {
            draw: self,
            writer,
            opt,
            material,
            x_min,
            x_max,
            y_min,
            y_max,
            spacing_45,
            x_count,
            y_count,
            x_remainder,
            y_remainder,
            x: x_min,
            y: y_min,
        };
        let total = x_count + y_count + i32::from(x_remainder + y_remainder >= spacing_45);
        for i in 0..total {
            gcode.push_str(&fill.step(i));
        }
        gcode
    }
}
