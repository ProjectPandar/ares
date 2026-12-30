//! `CalibPressureAdvancePattern` (`calib.cpp:621-1035`).

use super::pa_draw::PaDraw;
use super::pa_gcode::PaWriterConfig;
use crate::{FloatOrPercent, Percent};

pub(super) const NUM_LAYERS: i32 = 4;
pub(super) const WALL_SIDE_LENGTH: f64 = 30.0;
pub(super) const CORNER_ANGLE: f64 = 90.0;
pub(super) const PATTERN_SPACING: f64 = 2.0;
pub(super) const GLYPH_PADDING_HORIZONTAL: f64 = 1.0;
pub(super) const GLYPH_PADDING_VERTICAL: f64 = 1.0;
pub(super) const HANDLE_XY_SIZE: f64 = 5.0;
pub(super) const HANDLE_SPACING: f64 = 1.2;

#[derive(Clone, Debug)]
pub(crate) struct PaPatternConfig {
    pub writer: PaWriterConfig,
    pub xy_offset: [f64; 2],
    pub bbl_tags: bool,
    pub start: f64,
    pub end: f64,
    pub step: f64,
    pub nozzle_diameter: f64,
    pub nozzle_diameter_first_layer: f64,
    pub line_width: FloatOrPercent,
    pub initial_layer_line_width: FloatOrPercent,
    pub layer_height: f64,
    pub initial_layer_print_height: f64,
    pub z_offset: f64,
    pub wall_loops: i32,
    pub initial_layer_speed: f64,
    pub outer_wall_speed: f64,
    pub outer_wall_acceleration: f64,
    pub filament_diameter: f64,
    pub filament_flow_ratio: f64,
    pub z_hop: f64,
    pub starting_point: [f64; 3],
    pub draw: PaDraw,
}

impl PaPatternConfig {
    pub(super) fn height_first_layer(&self) -> f64 {
        self.initial_layer_print_height
    }

    pub(super) fn height_layer(&self) -> f64 {
        self.layer_height
    }

    pub(super) fn line_width_first_layer(&self) -> f64 {
        let width = resolve_float_or_percent(
            self.initial_layer_line_width,
            self.nozzle_diameter_first_layer,
        );
        if width <= 0.0 {
            crate::project_slice::calibration_auto_width(self.nozzle_diameter_first_layer)
        } else {
            width
        }
    }

    pub(super) fn line_width(&self) -> f64 {
        let width = resolve_float_or_percent(self.line_width, self.nozzle_diameter);
        if width <= 0.0 {
            crate::project_slice::calibration_auto_width(self.nozzle_diameter)
        } else {
            width
        }
    }

    pub(super) fn line_spacing(&self) -> f64 {
        self.line_width() - self.height_layer() * (1.0 - std::f64::consts::PI / 4.0)
    }

    pub(super) fn line_spacing_first_layer(&self) -> f64 {
        self.line_width_first_layer()
            - self.height_first_layer() * (1.0 - std::f64::consts::PI / 4.0)
    }

    pub(super) fn line_spacing_angle(&self) -> f64 {
        self.line_spacing() / (CORNER_ANGLE.to_radians() / 2.0).sin()
    }

    pub(super) fn frame_size_y(&self) -> f64 {
        (CORNER_ANGLE / 2.0).to_radians().sin() * WALL_SIDE_LENGTH * 2.0
    }

    pub(super) fn num_patterns(&self) -> i32 {
        ((self.end - self.start) / self.step + 1.0).ceil() as i32
    }

    pub(super) fn object_size_x(&self) -> f64 {
        let patterns = f64::from(self.num_patterns());
        let walls = f64::from(self.wall_loops);
        patterns * (walls - 1.0) * self.line_spacing_angle()
            + (patterns - 1.0) * (PATTERN_SPACING + self.line_width())
            + (CORNER_ANGLE / 2.0).to_radians().cos() * WALL_SIDE_LENGTH
            + self.line_spacing_first_layer() * walls
    }

    pub(super) fn object_size_y(&self) -> f64 {
        2.0 * (CORNER_ANGLE / 2.0).to_radians().sin() * WALL_SIDE_LENGTH
            + self.max_numbering_height()
            + GLYPH_PADDING_VERTICAL * 2.0
            + self.line_width_first_layer()
    }

    pub(super) fn pattern_shift(&self) -> f64 {
        f64::from(self.wall_loops - 1) * self.line_spacing_first_layer()
            + self.line_width_first_layer()
            + GLYPH_PADDING_HORIZONTAL
    }

    pub(super) fn glyph_length_x(&self) -> f64 {
        self.line_width() + 2.0 * self.draw.digit_segment_len
    }

    pub(super) fn glyph_start_x(&self, pattern_i: i32) -> f64 {
        let i = f64::from(pattern_i);
        let walls = f64::from(self.wall_loops);
        let mut x = self.starting_point[0]
            + self.pattern_shift()
            + i * (walls - 1.0) * self.line_spacing_angle()
            + i * self.line_width()
            + i * PATTERN_SPACING;
        x += walls * self.line_spacing_angle() / 2.0;
        x -= self.glyph_length_x() / 2.0;
        x
    }

    pub(super) fn max_numbering_length(&self) -> usize {
        let mut most = 0usize;
        let mut i = 0;
        while i < self.num_patterns() {
            let value = self.start + f64::from(i) * self.step;
            let len = super::pa_digits::convert_number_to_string(value, 0).len();
            most = most.max(len);
            i += 2;
        }
        let accel =
            super::pa_digits::convert_number_to_string(self.outer_wall_acceleration, 0).len();
        most = most.max(accel);
        most.min(self.draw.max_number_len)
    }

    pub(super) fn max_numbering_height(&self) -> f64 {
        let num = self.max_numbering_length() as f64;
        num * self.draw.digit_segment_len + (num - 1.0) * self.draw.digit_gap_len
    }

    pub(super) fn speed_adjust(speed: f64) -> f64 {
        PaDraw::speed_adjust(speed)
    }

    pub(super) fn flow_val(&self) -> f64 {
        self.outer_wall_speed
            * crate::project_slice::calibration_flow_volume(self.line_width(), self.height_layer())
                .unwrap_or(0.0)
            * self.filament_flow_ratio
    }

    pub(super) fn role_tag(&self, role: &str) -> String {
        let tags = crate::project_slice::gcode_emit::tags::Tags::from_bbl(self.bbl_tags);
        let mut line = tags.feature(role);
        line.push('\n');
        line
    }
}

fn resolve_float_or_percent(value: FloatOrPercent, nozzle: f64) -> f64 {
    match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(Percent(percent)) => nozzle * percent / 100.0,
    }
}
