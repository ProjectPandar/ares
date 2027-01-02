//! `MotionOptions` field assembly (split from `fields.rs`).

use super::super::super::MotionOptions;
use super::super::super::helpers::{
    absolute, extruder_limit_float, machine_acceleration_limit, use_mach_limits,
};
use super::super::super::nullable_float_at;
use super::super::context::Prelude;
use crate::{Nullable, OrcaBool, options::vector_at::fop_at};

pub(in crate::project_slice::gcode_emit::motion::options::build) fn assemble(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    prelude: Prelude<'_>,
) -> MotionOptions {
    let wipe_tail = super::wipe::tail(&prelude);
    let Prelude {
        full,
        gcode,
        filament,
        filament_diameter,
        travel_speed,
        heads,
        ..
    } = prelude;
    let use_mach_limits = use_mach_limits(full.printer.gcode.gcode_flavor);
    let fi = heads.filament;
    let mut options = MotionOptions {
        high_precision_gcode: full.process.gcode.high_precision_gcode.0,
        adaptive_pa: crate::project_slice::gcode_emit::adaptive_pa::Options::new(
            full,
            fi,
            traversal.calibration.clone(),
        ),
        nozzle_config_index: heads.process,
        filament_config_index: fi,
        extruder_config_index: heads.extruder,
        // `filament_crossection` (Extruder.hpp:61): `diameter*diameter*0.25*PI`
        // — the multiplication order matters for f64 parity with upstream.
        filament_area: filament_diameter * filament_diameter * 0.25 * std::f64::consts::PI,
        filament_diameter,
        filament_density: gcode
            .filament_density
            .0
            .get(filament)
            .or_else(|| gcode.filament_density.0.first())
            .map_or(0.0, |value| value.0),
        filament_flow_ratio: nullable_float_at(&gcode.filament_flow_ratio, fi, 1.0),
        max_volumetric_speed: gcode
            .filament_max_volumetric_speed
            .0
            .get(fi)
            .or_else(|| gcode.filament_max_volumetric_speed.0.first())
            .map_or(0.0, |value| value.0),
        filament_adaptive_volumetric_speed: gcode
            .filament_adaptive_volumetric_speed
            .get(fi)
            .or_else(|| gcode.filament_adaptive_volumetric_speed.first())
            .is_some_and(|value| !matches!(value, Nullable::Value(OrcaBool(false)))),
        volumetric_speed_coefficients: gcode
            .volumetric_speed_coefficients
            .0
            .get(fi)
            .or_else(|| gcode.volumetric_speed_coefficients.0.first())
            .cloned()
            .unwrap_or_default(),
        travel_feedrate: travel_speed * 60.0,
        z_travel_feedrate: gcode.travel_speed_z.get_at(heads.travel) * 60.0,
        first_layer_travel_feedrate: absolute(
            fop_at(
                &gcode.initial_layer_travel_speed,
                heads.travel,
                "initial_layer_travel_speed",
            ),
            travel_speed,
        ) * 60.0,
        initial_layer_speed: full.process.print.initial_layer_speed.get_at(heads.process),
        initial_layer_infill_speed: full
            .process
            .print
            .initial_layer_infill_speed
            .get_at(heads.process),
        skirt_speed: full.process.print.skirt_speed.0,
        resonance_avoidance: full.printer.machine.resonance_avoidance.0.then_some((
            full.printer.machine.min_resonance_avoidance_speed.0,
            full.printer.machine.max_resonance_avoidance_speed.0,
        )),
        slow_down_layers: full.process.print.slow_down_layers.0.max(0) as u32,
        enable_overhang_bridge_fan: full
            .filament
            .print
            .enable_overhang_bridge_fan
            .0
            .get(fi)
            .or_else(|| full.filament.print.enable_overhang_bridge_fan.0.first())
            .is_some_and(|value| value.0),

        overhang_fan_threshold: full
            .filament
            .print
            .overhang_fan_threshold
            .get(fi)
            .or_else(|| full.filament.print.overhang_fan_threshold.first())
            .copied()
            .unwrap_or_default(),
        role_change_machine: gcode.change_extrusion_role_gcode.0.clone(),
        role_change_process: gcode.process_change_extrusion_role_gcode.0.clone(),
        role_change_filament: gcode
            .filament_change_extrusion_role_gcode
            .0
            .get(filament)
            .or_else(|| gcode.filament_change_extrusion_role_gcode.0.first())
            .cloned()
            .unwrap_or_default(),

        support_interface_fan_enabled: full
            .filament
            .print
            .support_material_interface_fan_speed
            .0
            .get(fi)
            .or_else(|| {
                full.filament
                    .print
                    .support_material_interface_fan_speed
                    .0
                    .first()
            })
            .is_some_and(|value| value.0 >= 0),
        ironing_fan_enabled: full
            .filament
            .print
            .ironing_fan_speed
            .0
            .get(fi)
            .or_else(|| full.filament.print.ironing_fan_speed.0.first())
            .is_some_and(|value| value.0 >= 0),
        max_junction_deviation: if use_mach_limits {
            extruder_limit_float(
                &full.printer.machine.machine_max_junction_deviation,
                heads.live,
            )
        } else {
            0.0
        },
        max_jerk_x: if use_mach_limits {
            extruder_limit_float(&full.printer.machine.machine_max_jerk_x, heads.live).round()
        } else {
            0.0
        },
        max_jerk_y: if use_mach_limits {
            extruder_limit_float(&full.printer.machine.machine_max_jerk_y, heads.live).round()
        } else {
            0.0
        },
        max_jerk_z: extruder_limit_float(&full.printer.machine.machine_max_jerk_z, heads.live),
        max_jerk_e: extruder_limit_float(&full.printer.machine.machine_max_jerk_e, heads.live),
        gcode_flavor: full.printer.gcode.gcode_flavor,
        gcode_comments: full.process.print.gcode_comments.0,
        belt_printer: full.printer.remaining.belt_printer.0,
        extrusion_role_markers: full.process.gcode.max_volumetric_extrusion_rate_slope.0 > 0.0,
        use_relative_e_distances: gcode.use_relative_e_distances.0,
        single_extruder_multi_material: gcode.single_extruder_multi_material.0,
        max_acceleration: machine_acceleration_limit(full, heads.live),
        max_travel_acceleration: if use_mach_limits
            && matches!(
                full.printer.gcode.gcode_flavor,
                crate::GCodeFlavor::Repetier
                    | crate::GCodeFlavor::MarlinFirmware
                    | crate::GCodeFlavor::RepRapFirmware
            ) {
            extruder_limit_float(
                &full.printer.machine.machine_max_acceleration_travel,
                heads.live,
            )
            .round() as u32
        } else {
            0
        },
        accel_to_decel_enable: gcode.accel_to_decel_enable.0,
        accel_to_decel_factor: gcode.accel_to_decel_factor.0,
        use_firmware_retraction: gcode.use_firmware_retraction.0,
        z_offset: traversal.resolved.views.full.printer.remaining.z_offset.0,
        reduce_infill_retraction: full.process.print.reduce_infill_retraction.0,
        retract_before_wipe: wipe_tail.retract_before_wipe,
        retract_after_wipe: wipe_tail.retract_after_wipe,
        nozzle_diameter: wipe_tail.nozzle_diameter,
        reduce_crossing_wall: full.process.print.reduce_crossing_wall.0,
        max_travel_detour_distance: full.process.print.max_travel_detour_distance,
        // GCode.cpp:9915 / GCodeWriter.cpp:1218 (345efec64c7b).
        enable_arc_fitting: !full.printer.remaining.belt_printer.0
            && gcode.enable_arc_fitting != crate::ArcFittingMode::Disabled,
        arc_fitting_tolerance: full.process.print.resolution.0,
        ..Default::default()
    };
    super::object::apply(&mut options, full, gcode, None, heads.process);
    super::retraction::apply(&mut options, &prelude, &traversal.resolved.views.runtime);
    // `GCode.cpp:3564,6136,6163`: initial region state is the print's
    // default region config; `nozzle_diameter` was set by `wipe::tail`.
    let nozzle = options.nozzle_diameter;
    super::super::region::apply(
        &mut options,
        prelude.full,
        None,
        prelude.wipe_travel_speed,
        nozzle,
    );
    options
}
