//! `CalibPressureAdvance` drawing primitives (`calib.cpp:60-619`).

use super::pa_gcode::PaWriter;

const EPSILON: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DigitMode {
    LeftToRight,
    BottomToTop,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawBoxOptArgs {
    pub is_filled: bool,
    pub num_perimeters: i32,
    pub height: f64,
    pub line_width: f64,
    pub speed: f64,
    pub e_per_mm: f64,
}

impl DrawBoxOptArgs {
    pub(crate) fn new(num_perimeters: i32, height: f64, line_width: f64, speed: f64) -> Self {
        Self {
            is_filled: false,
            num_perimeters,
            height,
            line_width,
            speed,
            e_per_mm: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PaMaterial {
    pub nozzle_diameter: f64,
    pub filament_diameter: f64,
    pub flow_ratio: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct PaMove<'a> {
    pub pt: [f64; 2],
    pub comment: &'a str,
    pub z: f64,
    pub layer_height: f64,
}

impl<'a> PaMove<'a> {
    pub(crate) const fn xy(pt: [f64; 2], comment: &'a str) -> Self {
        Self {
            pt,
            comment,
            z: 0.0,
            layer_height: -1.0,
        }
    }

    pub(crate) const fn hop(pt: [f64; 2], comment: &'a str, z: f64, layer_height: f64) -> Self {
        Self {
            pt,
            comment,
            z,
            layer_height,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PaLineStyle<'a> {
    pub line_width: f64,
    pub layer_height: f64,
    pub speed: f64,
    pub comment: &'a str,
    pub e_per_mm: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct PaBox {
    pub min_x: f64,
    pub min_y: f64,
    pub size_x: f64,
    pub size_y: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct PaDraw {
    pub last_pos: [f64; 2],
    pub mode: DigitMode,
    pub number_len: usize,
    pub max_number_len: usize,
    pub digit_segment_len: f64,
    pub digit_gap_len: f64,
    pub encroachment: f64,
}

impl PaDraw {
    pub(crate) fn new(mode: DigitMode) -> Self {
        Self {
            last_pos: [0.0; 2],
            mode,
            number_len: 5,
            max_number_len: 5,
            digit_segment_len: 2.0,
            digit_gap_len: 1.0,
            encroachment: 1.0 / 3.0,
        }
    }

    pub(crate) fn number_spacing(&self) -> f64 {
        self.digit_segment_len + self.digit_gap_len
    }

    pub(crate) fn speed_adjust(speed: f64) -> f64 {
        speed * 60.0
    }

    pub(crate) fn e_per_mm(
        line_width: f64,
        layer_height: f64,
        _nozzle_diameter: f64,
        filament_diameter: f64,
        print_flow_ratio: f64,
    ) -> f64 {
        let width = line_width as f32;
        let height = layer_height as f32;
        let spacing_factor = 1.0 - 0.25 * std::f64::consts::PI;
        let flow = f64::from(
            (f64::from(height) * (f64::from(width) - f64::from(height) * spacing_factor)) as f32,
        );
        let filament_area = std::f64::consts::PI * (filament_diameter / 2.0).powi(2);
        flow * print_flow_ratio / filament_area
    }

    pub(crate) fn move_to(&mut self, writer: &mut PaWriter, target: PaMove<'_>) -> String {
        let PaMove {
            pt,
            comment,
            z,
            layer_height,
        } = target;
        let mut gcode = writer.retract();
        if z > EPSILON && layer_height >= 0.0 {
            gcode.push_str(&writer.travel_to_z(z, "Z-hop"));
            gcode.push_str(&writer.travel_to_xy(pt, comment));
            gcode.push_str(&writer.travel_to_z(layer_height, "undo Z-hop"));
        } else {
            gcode.push_str(&writer.travel_to_xy(pt, comment));
        }
        gcode.push_str(&writer.unretract());
        self.last_pos = pt;
        gcode
    }

    pub(crate) fn draw_line(
        &mut self,
        writer: &mut PaWriter,
        to_pt: [f64; 2],
        style: PaLineStyle<'_>,
        material: PaMaterial,
    ) -> String {
        let PaLineStyle {
            line_width,
            layer_height,
            speed,
            comment,
            e_per_mm,
        } = style;
        let e_per_mm = if e_per_mm <= 0.0 {
            Self::e_per_mm(
                line_width,
                layer_height,
                material.nozzle_diameter,
                material.filament_diameter,
                material.flow_ratio,
            )
        } else {
            e_per_mm
        };
        let length = (to_pt[0] - self.last_pos[0]).hypot(to_pt[1] - self.last_pos[1]);
        let de = e_per_mm * length;
        let mut gcode = writer.set_speed(speed);
        gcode.push_str(&writer.extrude_to_xy(to_pt, de, comment));
        self.last_pos = to_pt;
        gcode
    }
}
