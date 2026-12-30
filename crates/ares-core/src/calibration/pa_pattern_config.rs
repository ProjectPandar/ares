//! `PaPatternConfig` construction from the resolved project settings.

use super::pa_draw::{DigitMode, PaDraw};
use super::pa_gcode::PaWriterConfig;
use super::pa_pattern::{
    GLYPH_PADDING_VERTICAL, HANDLE_SPACING, HANDLE_XY_SIZE, NUM_LAYERS, PaPatternConfig,
};
use crate::options::{OrcaFloat, OrcaFloatsNullable};
use crate::{CustomGCodeInfo, FloatOrPercent, Nullable, ProjectSettings};

fn nullable_float(values: &OrcaFloatsNullable, index: usize) -> f64 {
    nullable_slice(&values.0, index)
}

fn nullable_slice(values: &[Nullable<OrcaFloat>], index: usize) -> f64 {
    match values.get(index).or_else(|| values.first()) {
        Some(Nullable::Value(value)) => value.0,
        _ => 0.0,
    }
}

fn absolute(value: FloatOrPercent, base: f64) -> f64 {
    match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(percent) => base * percent.0 / 100.0,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PaPatternPlacement {
    pub starting_point: [f64; 3],
    pub xy_offset: [f64; 2],
    pub speed_accel: Option<(f64, f64)>,
}

impl PaPatternConfig {
    pub(crate) fn from_settings(
        settings: &ProjectSettings,
        is_bbl: bool,
        params: &crate::CalibParams,
        placement: PaPatternPlacement,
    ) -> Self {
        let PaPatternPlacement {
            starting_point,
            xy_offset,
            speed_accel,
        } = placement;
        let (start, end, step, extruder_id) =
            (params.start, params.end, params.step, params.extruder_id);
        let idx = extruder_id.max(0) as usize;
        let travel = nullable_float(&settings.process.gcode.travel_speed, idx);
        let initial_travel = match settings
            .process
            .gcode
            .initial_layer_travel_speed
            .value_at(idx)
        {
            Some(value) => absolute(value, travel),
            None => travel,
        };
        let travel_z = nullable_float(&settings.process.gcode.travel_speed_z, idx);
        let retraction_speed = settings
            .project
            .gcode
            .retraction_speed
            .0
            .first()
            .map_or(30.0, |value| value.0);
        let deretraction_speed = settings
            .project
            .gcode
            .deretraction_speed
            .0
            .first()
            .map_or(0.0, |value| value.0);
        let deretraction_speed = if deretraction_speed > 0.0 {
            deretraction_speed
        } else {
            retraction_speed
        };
        let max_accel = settings
            .printer
            .machine
            .machine_max_acceleration_extruding
            .0
            .first()
            .map_or(0, |value| value.0.round() as u32);
        let first = |values: &[OrcaFloat]| values.first().map_or(0.0, |value| value.0);
        let writer = PaWriterConfig {
            flavor: settings.printer.gcode.gcode_flavor,
            is_bbl,
            use_relative_e: settings.printer.gcode.use_relative_e_distances.0,
            high_precision: settings.process.gcode.high_precision_gcode.0,
            // `GCodeWriter::full_gcode_comment` is true when the pattern is
            // generated before `GCode::process` sets it from `gcode_comments`.
            comments: true,
            travel_speed: travel,
            initial_layer_travel_speed: initial_travel,
            travel_speed_z: travel_z,
            retraction_length: settings
                .project
                .gcode
                .retraction_length
                .0
                .first()
                .map_or(0.8, |value| value.0),
            retract_restart_extra: settings
                .project
                .gcode
                .retract_restart_extra
                .0
                .first()
                .map_or(0.0, |value| value.0),
            retraction_speed,
            deretraction_speed,
            use_firmware_retraction: settings.printer.gcode.use_firmware_retraction.0,
            accel_to_decel_enable: settings.process.gcode.accel_to_decel_enable.0,
            accel_to_decel_factor: settings.process.gcode.accel_to_decel_factor.0,
            max_acceleration: (max_accel > 0).then_some(max_accel),
            max_jerk_x: first(&settings.printer.machine.machine_max_jerk_x.0),
            max_jerk_y: first(&settings.printer.machine.machine_max_jerk_y.0),
            max_jerk_z: first(&settings.printer.machine.machine_max_jerk_z.0),
            max_jerk_e: first(&settings.printer.machine.machine_max_jerk_e.0),
        };
        let nozzle_diameter = settings
            .project
            .print
            .nozzle_diameter
            .0
            .get(idx)
            .or_else(|| settings.project.print.nozzle_diameter.0.first())
            .map_or(0.4, |value| value.0);
        let outer_wall_speed = speed_accel
            .map(|(speed, _)| speed)
            .unwrap_or_else(|| nullable_float(&settings.process.region.outer_wall_speed, idx));
        let outer_wall_acceleration = speed_accel.map(|(_, accel)| accel).unwrap_or_else(|| {
            nullable_float(&settings.process.object.outer_wall_acceleration, idx)
        });
        Self {
            writer,
            xy_offset,
            // `GCodeProcessor::s_IsBBLPrinter` defaults to true; the pattern is
            // generated before `Print::process` overwrites it from the printer.
            bbl_tags: true,
            start,
            end,
            step,
            nozzle_diameter,
            line_width: settings.process.object.line_width,
            initial_layer_line_width: settings.process.print.initial_layer_line_width,
            layer_height: settings.process.object.layer_height.0,
            initial_layer_print_height: settings.process.print.initial_layer_print_height.0,
            z_offset: settings.printer.remaining.z_offset.0,
            wall_loops: settings.process.region.wall_loops.0,
            initial_layer_speed: nullable_float(&settings.process.print.initial_layer_speed, idx),
            outer_wall_speed,
            outer_wall_acceleration,
            filament_diameter: settings
                .filament
                .gcode
                .filament_diameter
                .0
                .first()
                .map_or(1.75, |value| value.0),
            filament_flow_ratio: nullable_slice(&settings.filament.gcode.filament_flow_ratio, 0),
            z_hop: settings
                .project
                .gcode
                .z_hop
                .0
                .first()
                .map_or(0.0, |value| value.0),
            starting_point,
            draw: PaDraw::new(DigitMode::BottomToTop),
        }
    }
}

impl PaPatternConfig {
    pub(crate) fn handle_xy_size() -> f64 {
        HANDLE_XY_SIZE
    }

    pub(crate) fn handle_spacing() -> f64 {
        HANDLE_SPACING
    }

    pub(crate) fn handle_pos_offset(&self) -> [f64; 3] {
        [
            -self.print_size_x() / 2.0 + HANDLE_XY_SIZE / 2.0 + HANDLE_SPACING,
            -self.max_numbering_height() / 2.0 - GLYPH_PADDING_VERTICAL,
            self.max_layer_z() / 2.0,
        ]
    }

    pub(crate) fn max_layer_z(&self) -> f64 {
        self.height_first_layer() + f64::from(NUM_LAYERS - 1) * self.height_layer()
    }

    pub(crate) fn print_size_x(&self) -> f64 {
        self.object_size_x() + self.pattern_shift()
    }

    pub(crate) fn print_size_y(&self) -> f64 {
        self.object_size_y()
    }
}

/// `CalibPressureAdvancePattern::_refresh_starting_point` (`calib.cpp:871-880`).
pub(crate) fn pattern_starting_point(project: &crate::Project, object: usize) -> [f64; 3] {
    let (min, max) = project.instance_bounding_box(object, 0);
    let mut start = [min[0], max[1], 0.0];
    start[0] -= PaPatternConfig::handle_spacing();
    start[1] -= (90.0_f64 / 2.0).to_radians().sin() * 30.0 + (max[1] - min[1]) / 2.0;
    start
}

/// `_calib_pa_pattern_gen_gcode` per-layer merge (`Plater.cpp:17161-17173`).
pub(crate) fn merge_pattern_gcodes(merged: &mut Option<CustomGCodeInfo>, info: CustomGCodeInfo) {
    let Some(first) = merged.as_mut() else {
        *merged = Some(info);
        return;
    };
    for (target, extra) in first.gcodes.iter_mut().zip(info.gcodes) {
        target.extra.push_str(&extra.extra);
    }
}
