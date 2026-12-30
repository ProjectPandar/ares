//! `GCode.cpp:4623-4660` PA Line replacement: the first-layer pattern
//! replaces all object layers.

use super::motion::EmitState;
use super::tags::Tags;
use crate::calibration::pa_draw::{DigitMode, PaDraw};
use crate::calibration::pa_gcode::{PaWriter, PaWriterConfig};
use crate::calibration::pa_line::{
    PaLineConfig, PaLineEnvironment, PaLineMaterial, PaLineRun, find_optimal_pa_speed,
};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
) -> Result<(), crate::SliceError> {
    let Some(params) = traversal.calibration.as_ref() else {
        return Ok(());
    };
    let options = &state.options;
    let settings = &traversal.resolved.views.full;
    let tags = Tags::of(traversal);
    let mut writer = PaWriter::new(
        PaWriterConfig {
            flavor: options.gcode_flavor,
            is_bbl: tags.is_bbl(),
            use_relative_e: options.use_relative_e_distances,
            high_precision: settings.process.gcode.high_precision_gcode.0,
            comments: options.gcode_comments,
            travel_speed: options.travel_feedrate / 60.0,
            initial_layer_travel_speed: options.first_layer_travel_feedrate / 60.0,
            travel_speed_z: options.z_travel_feedrate / 60.0,
            retraction_length: options.retraction_length,
            retract_restart_extra: options.retract_restart_extra,
            retraction_speed: options.retraction_feedrate / 60.0,
            deretraction_speed: options.deretraction_feedrate / 60.0,
            use_firmware_retraction: options.use_firmware_retraction,
            accel_to_decel_enable: options.accel_to_decel_enable,
            accel_to_decel_factor: options.accel_to_decel_factor,
            max_acceleration: (options.max_acceleration > 0).then_some(options.max_acceleration),
            max_jerk_x: options.max_jerk_x,
            max_jerk_y: options.max_jerk_y,
            max_jerk_z: options.max_jerk_z,
            max_jerk_e: options.max_jerk_e,
        },
        {
            let offset = state.xy_offset_f32();
            [f64::from(offset[0]), f64::from(offset[1])]
        },
    );
    writer.pos = [state.x, state.y, state.writer_z.unwrap_or(0.0)];
    writer.e = state.extruder.e_position;
    writer.retracted = state.extruder.retracted_amount;
    writer.restart_extra = state.extruder.restart_extra;
    writer.last_acceleration = state.last_acceleration.unwrap_or(0);
    writer.last_jerk = state.last_jerk.unwrap_or(0.0);
    writer.e_carry = state.extruder.e_rounding_carry;
    let layer_height = settings.process.print.initial_layer_print_height.0;
    let bed_points: Vec<[f64; 2]> = settings
        .printer
        .remaining
        .printable_area
        .0
        .iter()
        .map(|point| [point.x, point.y])
        .collect();
    let mut config = PaLineConfig::new(
        options.nozzle_diameter,
        layer_height,
        options.z_offset,
        PaLineMaterial {
            print_flow_ratio: options.print_flow_ratio,
            filament_diameter: options.filament_diameter,
            filament_flow_ratio: options.filament_flow_ratio,
        },
        PaLineEnvironment {
            bed_points,
            bbl_tags: tags.is_bbl(),
            draw_numbers: params.print_numbers,
        },
    );
    let outer_wall_speed = settings
        .process
        .region
        .outer_wall_speed
        .get_at(state.extruders.active_physical());
    let max_volumetric_speed = settings
        .filament
        .gcode
        .filament_max_volumetric_speed
        .0
        .get(options.filament_config_index)
        .or_else(|| {
            settings
                .filament
                .gcode
                .filament_max_volumetric_speed
                .0
                .first()
        })
        .map_or(0.0, |value| value.0);
    let fast = find_optimal_pa_speed(
        config.line_width,
        config.layer_height,
        config.nozzle_diameter,
        max_volumetric_speed,
        Some(outer_wall_speed),
    );
    let slow = (fast / 10.0).max(10.0);
    let fast = if fast < slow + 5.0 { slow + 5.0 } else { fast };
    config.fast_speed = fast;
    config.slow_speed = slow;
    let mut gcode = Vec::new();
    gcode.extend_from_slice(tags.layer_change().as_bytes());
    gcode.push(b'\n');
    let accel = (options.outer_wall_acceleration + 0.5).floor() as u32;
    if accel > 0 {
        gcode.extend_from_slice(writer.set_print_acceleration(accel).as_bytes());
    }
    if options.outer_wall_jerk > 0.0 {
        gcode.extend_from_slice(writer.set_jerk_xy(options.outer_wall_jerk).as_bytes());
    }
    let count = ((params.end - params.start) / params.step).ceil().round() as i32 + 1;
    let mut draw = PaDraw::new(DigitMode::LeftToRight);
    let pattern = config.generate_test(
        &mut writer,
        &mut draw,
        PaLineRun {
            start_pa: params.start,
            step_pa: params.step,
            count,
        },
    );
    gcode.extend_from_slice(pattern.as_bytes());
    output.extend_from_slice(&gcode);
    state.x = writer.pos[0];
    state.y = writer.pos[1];
    state.writer_z = Some(writer.pos[2]);
    state.layer_z = writer.pos[2];
    state.extruder.e_position = writer.e;
    state.extruder.private_e_position = writer.e;
    state.extruder.retracted_amount = writer.retracted;
    state.extruder.retracted = writer.retracted > 0.0;
    state.extruder.restart_extra = writer.restart_extra;
    state.extruder.e_rounding_carry = writer.e_carry;
    state.last_acceleration = (writer.last_acceleration != 0).then_some(writer.last_acceleration);
    state.last_jerk = (writer.last_jerk > 0.0).then_some(writer.last_jerk);
    state.extruder.filament_used += writer.filament_used;
    Ok(())
}
