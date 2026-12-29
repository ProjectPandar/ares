use super::super::filament_change::unloads_filament;
use super::super::motion::{IndexedMotion, KlipperConfig, MotionBlock, MotionKind};
use super::super::motion_util::strtod_word;
use super::{SeamDetector, command_word, is_command, word};
use crate::GCodeFlavor;

pub(super) fn bed_temperature_too_high(
    highest_bed_temperature: i32,
    total_volumes_per_extruder: &[f64],
    settings: &crate::ProjectSettings,
) -> bool {
    // GCodeProcessor.cpp:8256–8270 checks only the filaments with recorded use.
    let temperatures = &settings.filament.gcode.temperature_vitrification.0;
    highest_bed_temperature != 0
        && total_volumes_per_extruder
            .iter()
            .enumerate()
            .any(|(id, volume)| {
                *volume != 0.0
                    && temperatures
                        .get(id)
                        // GCodeProcessor.cpp:3210 uses Config.hpp:676–680 get_at.
                        .or_else(|| temperatures.first())
                        .is_some_and(|t| t.0 != 0 && highest_bed_temperature >= t.0)
            })
}

/// `Print::get_hrc_by_nozzle_type` (`Print.cpp:4575-4606`, `resources/info/nozzle_info.json`).
fn nozzle_type_hrc(nozzle_type: &crate::Nullable<crate::NozzleType>) -> i32 {
    match nozzle_type {
        crate::Nullable::Value(crate::NozzleType::HardenedSteel) => 55,
        crate::Nullable::Value(crate::NozzleType::StainlessSteel) => 20,
        crate::Nullable::Value(crate::NozzleType::TungstenCarbide) => 85,
        crate::Nullable::Value(crate::NozzleType::Brass) => 2,
        crate::Nullable::Value(crate::NozzleType::Undefine) | crate::Nullable::Nil => 0,
    }
}

/// `GCodeProcessor::update_slice_warnings` (`GCodeProcessor.cpp:8273-8305`).
pub(super) fn nozzle_hrc_too_low(
    total_volumes_per_extruder: &[f64],
    settings: &crate::ProjectSettings,
) -> bool {
    let override_hrc = settings.printer.gcode.nozzle_hrc.0;
    let nozzle_hrcs: Vec<i32> = settings
        .printer
        .gcode
        .nozzle_type
        .0
        .iter()
        .map(|nozzle_type| {
            if override_hrc > 0 {
                override_hrc
            } else {
                nozzle_type_hrc(nozzle_type)
            }
        })
        .collect();
    let required = &settings.filament.gcode.required_nozzle_hrc.0;
    let filament_count = settings.filament.gcode.filament_diameter.0.len();
    let filament_map = &settings.project.gcode.filament_map.0;
    total_volumes_per_extruder
        .iter()
        .enumerate()
        .any(|(id, volume)| {
            if *volume == 0.0 {
                return false;
            }
            // GCodeProcessor.cpp:3179,3208,8288-8289: get_at(id) within filament_count.
            let filament_hrc = if id < filament_count {
                required
                    .get(id)
                    .or_else(|| required.first())
                    .map_or(0, |value| value.0)
            } else {
                0
            };
            // GCodeProcessor.cpp:3268-3272,8291-8292: 1-based filament_map to 0-based extruder.
            let extruder_id = filament_map
                .get(id)
                .map_or(-1, |value| value.0.wrapping_sub(1));
            let extruder_hrc = usize::try_from(extruder_id)
                .ok()
                .and_then(|idx| nozzle_hrcs.get(idx).copied())
                .unwrap_or(0);
            extruder_hrc != 0 && extruder_hrc < filament_hrc
        })
}

/// `GCode.cpp:2987-2997`: timelapse warning bits over the effective settings.
pub(super) fn timelapse_warning_code(settings: &crate::ProjectSettings) -> u8 {
    let i3 = settings.printer.gcode.printer_structure == crate::PrinterStructure::I3;
    let mut code = 0u8;
    if i3 && settings.process.print.spiral_mode.0 {
        code += 1;
    }
    if i3 && settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject {
        code += 2;
    }
    if settings.process.print.timelapse_type == crate::ProcessTimelapseType::Smooth
        && !settings.process.print.enable_prime_tower.0
    {
        code += 4;
    }
    code
}

pub(super) fn tool_change_block(klipper: KlipperConfig) -> MotionBlock {
    MotionBlock {
        klipper,
        junction_deviation: 0.0,
        virtual_motion: false,
        distance: 0.0,
        delta: [0.0; 4],
        speed: 0.0,
        acceleration: 0.0,
        centripetal_acceleration: 0.0,
        max_feedrate: [0.0; 4],
        max_acceleration: [0.0; 4],
        jerk: [0.0; 4],
        extrude_factor: 1.0,
        // Tool_change never enters g1_times_cache or advances
        // the G1 ID, including zero-duration transitions.
        e_only: true,
        kind: MotionKind::ToolChange,
        smooth_arc: None,
    }
}

/// `process_G1:5693-5706`: only a stored Seam restores the saved Vec3f endpoint.
pub(super) fn associate_linear_seam(
    seams: &mut SeamDetector,
    extruding: bool,
    position: &mut [f64; 3],
) -> Option<[f32; 3]> {
    let seam = seams.associate(extruding, *position);
    if seam.is_some() {
        *position = position.map(|value| f64::from(value as f32));
    }
    seam
}

/// The `Seam` vertex each arc segment's `process_G1` stores, if any; a
/// seam-carrying or non-cacheable segment stays out of `g1_times_cache`.
pub(super) fn arc_seams(
    seams: &mut SeamDetector,
    motion_blocks: &[IndexedMotion],
    arc_start: [f64; 3],
    wiping: bool,
    (seam_vertices, cache_eligible): (&mut Vec<Option<[f32; 3]>>, &mut Vec<bool>),
) {
    let mut position = arc_start;
    for IndexedMotion { block, .. } in motion_blocks {
        let end = std::array::from_fn::<_, 3, _>(|i| position[i] + block.delta[i]);
        let extruding =
            !wiping && block.delta[3] > 0.0 && (block.delta[0] != 0.0 || block.delta[1] != 0.0);
        position = end;
        let seam = seams.associate(extruding, end);
        cache_eligible.push((!block.e_only || wiping) && seam.is_none());
        seam_vertices.push(seam);
    }
}

pub(super) fn classify_motion_seams(
    (command, arc_start): (&str, [f64; 3]),
    seams: &mut SeamDetector,
    motion_blocks: &[IndexedMotion],
    state: &mut super::MotionState,
    (seam_vertices, cache_eligible): (&mut Vec<Option<[f32; 3]>>, &mut Vec<bool>),
) {
    seam_vertices.clear();
    cache_eligible.clear();
    // Linear commands produce at most one block; only arcs subdivide.
    // `GCodeProcessor::process_G10/G11` calls `process_G1` after
    // `--m_g1_line_id` (`GCodeProcessor.cpp:4873-4893`), so the
    // fake firmware retract/unretract delta runs the same seam
    // lifecycle (`:4192-4234`) and can close a pending Outer wall
    // seam before the following travel.
    if (is_command(command, "G0")
        || is_command(command, "G1")
        || is_command(command, "G28")
        || is_command(command, "G10")
        || is_command(command, "G11")
        || is_command(command, "RESTORE_GCODE_STATE"))
        && let Some(IndexedMotion { block, .. }) = motion_blocks.first()
    {
        let extruding = !state.wiping
            && block.delta[3] > 0.0
            && (block.delta[0] != 0.0 || block.delta[1] != 0.0);
        let seam_vertex = associate_linear_seam(seams, extruding, &mut state.position);
        cache_eligible.push((!block.e_only || state.wiping) && seam_vertex.is_none());
        seam_vertices.push(seam_vertex);
    } else if (is_command(command, "G2") || is_command(command, "G3")) && !motion_blocks.is_empty()
    {
        arc_seams(
            seams,
            motion_blocks,
            arc_start,
            state.wiping,
            (seam_vertices, cache_eligible),
        );
    }
}

/// `process_M400:6968-6981`: bare Klipper M400 also synchronizes with zero delay, as do the
/// Klipper temperature waits `process_M109:6671-6689` and `process_M190:6735-6742`, including
/// through `process_VM109:6691-6693`.
pub(super) fn synchronizes_planner(
    code: &str,
    measured_g29: bool,
    flavor: GCodeFlavor,
    skip_end_gcode_delays: bool,
) -> bool {
    let command = command_word(code);
    if skip_end_gcode_delays
        && is_command(command, "M400")
        && (strtod_word(code, 'S').is_some() || strtod_word(code, 'P').is_some())
    {
        return false;
    }
    is_command(command, "M1")
        || ((is_command(command, "M400")
            || is_command(command, "M109")
            || is_command(command, "VM109")
            || is_command(command, "M190"))
            && flavor == GCodeFlavor::Klipper)
        || ((is_command(command, "G4") || is_command(command, "M400"))
            && (strtod_word(code, 'S').is_some() || strtod_word(code, 'P').is_some()))
        || measured_g29
        || (is_command(command, "M191") && strtod_word(code, 'S').unwrap_or(0.0) > 40.0)
        || (is_command(command, "G92") && word(code, 'E').is_none())
        || unloads_filament(code)
        || (is_command(command, "SYNC") && strtod_word(code, 'T').is_some())
}
