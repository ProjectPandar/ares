//! `GCodeProcessorResult::moves` recording (`GCodeProcessor.cpp:3113-3330`
//! tags, `:3812-4234` `process_G1`, `:5004-5081` M104/M106/M107/M109,
//! `:5540-5605` filament change, `:5630-5718` `store_move_vertex`).

pub(super) mod actual_speed;
pub(super) mod dynamics;
mod extrusion;
pub(super) mod insert;
mod timing;
pub(in crate::project_slice::gcode_emit::processor) use extrusion::move_type;
pub(super) mod tags;

use super::estimate::options_z::Corrector;
use super::motion::MotionState;
use super::motion_util::{MMMIN_TO_MMSEC, command_word, is_command, word};
use crate::ExtrusionRole;
use crate::gcode_processor::printable_area::TagChange;
use crate::gcode_processor::{CustomGCodeItem, EMoveType, GCodeProcessorResult, MoveVertex};
use crate::options::GCodeFlavor;
use dynamics::PreviewMachine;
use tags::{ParsedLine, Tags};
pub(super) use timing::RecordMode;

const DEFAULT_TOOLPATH_WIDTH: f32 = 0.4;
const DEFAULT_TOOLPATH_HEIGHT: f32 = 0.2;
const WIPE_WIDTH: f32 = 0.05;
const WIPE_HEIGHT: f32 = 0.05;

/// One `process_G1` displacement (a linear move or one arc segment).
#[derive(Clone, Copy)]
pub(super) struct RecordedMotion {
    /// 1-based processor input line.
    pub(super) source: usize,
    /// Absolute XYZE before and after the move.
    pub(super) start: [f64; 4],
    pub(super) end: [f64; 4],
    pub(super) wiping: bool,
    /// `G1DiscretizationOrigin::G1`; arc segments are `G2G3`.
    pub(super) linear: bool,
    /// `SeamsDetector` closing midpoint associated with this move.
    pub(super) seam: Option<[f32; 3]>,
}

pub(super) struct MoveRecorder<'a> {
    mode: RecordMode,
    mass_locator: Option<&'a super::super::object_mass::Locator<'a>>,
    masses: Vec<crate::gcode_processor::ObjectMass>,
    filament_densities: &'a [crate::OrcaFloat],
    total_travel_distance: f32,
    moves: crate::gcode_processor::ChunkedMoves,
    custom_gcode_per_print_z: Vec<CustomGCodeItem>,
    last_default_color: usize,
    color_change_volume: f64,
    color_change_volumes: Vec<f64>,
    /// The `custom_gcode_per_print_z` item of a pending `set()`.
    pending_option: Option<usize>,
    options_z: Corrector,
    tags: &'static Tags,
    role: ExtrusionRole,
    processing_start_custom_gcode: bool,
    layer_id: u32,
    forced_width: f32,
    forced_height: f32,
    position_origin: [f64; 2],
    belt_printer: bool,
    object_label_id: i32,
    print_z: f32,
    tag_changes: Vec<TagChange>,
    width: f32,
    height: f32,
    mm3_per_mm: f32,
    travel_dist: f32,
    extruded_last_z: f32,
    fan_speed: f32,
    feedrate: f32,
    filament: usize,
    extruder_temps: Vec<f32>,
    extruder_colors: Vec<u8>,
    cp_color_current: u8,
    cp_color_counter: u8,
    extruder_offsets: Vec<[f32; 2]>,
    filament_diameters: Vec<f32>,
    z_offset: f32,
    first_layer_height: f32,
    spiral_vase_mode: bool,
    /// `m_last_line_id`, in processor input lines.
    last_line_id: u32,
    flavor: GCodeFlavor,
    /// Normal-mode machine state at the start of the current line.
    machine: PreviewMachine,
    /// `m_pressure_advance`; upstream leaves it uninitialized (UB, not ported).
    pressure_advance: f32,
    /// `GCodeProcessorResult::belt_tilt_angle` (`GCodeProcessor.hpp:369-371`).
    belt_tilt_angle: f32,
    belt_z_origin: f32,
    /// `m_in_config_block` (`GCodeProcessor.cpp:4465-4472`).
    in_config_block: bool,
}

impl<'a> MoveRecorder<'a> {
    /// `GCodeProcessor.cpp:6555-6556`: record the belt machine-Z origin at `G92 Z`.
    pub(super) fn record_g92_belt_z_origin(&mut self, origin_z: f64) {
        if self.belt_tilt_angle != 0.0 {
            self.belt_z_origin = origin_z as f32;
        }
    }

    /// Normal-mode machine state at the start of the next input line.
    #[inline(always)]
    pub(super) fn machine(&mut self, state: &MotionState) {
        if self.mode == RecordMode::Full {
            self.machine = PreviewMachine::new(state);
        }
    }

    #[inline(always)]
    pub(super) fn is_first_layer(&self) -> bool {
        // GCodeProcessor.cpp:5459,5879: startup moves also belong to layer one.
        self.layer_id <= 1
    }

    pub(super) const fn layer_count(&self) -> u32 {
        self.layer_id
    }

    /// Tag comments and the non-motion state commands of one input line.
    /// `position` is the machine XYZE at the start of the line.
    pub(super) fn line(
        &mut self,
        source: usize,
        line: ParsedLine<'_>,
        g1_line_id: usize,
        position: [f64; 4],
    ) {
        if self.mode == RecordMode::StatsOnly {
            if let Some(comment) = line.raw.strip_prefix(';') {
                self.tag_state(source, comment, g1_line_id);
            }
            return;
        }
        let source_code = match line.raw.strip_prefix(';') {
            Some(comment) if comment.len() > 1 && comment.starts_with(['V', 'v']) => comment,
            Some(_) => {
                if line.raw.len() > 2 {
                    self.tag(source, line, g1_line_id, position);
                }
                return;
            }
            None => line.raw,
        };
        if self.mode != RecordMode::Full {
            return;
        }
        let code = source_code.split(';').next().unwrap_or_default().trim();
        let command = command_word(code);
        let filament = self.filament;
        if is_command(command, "M104") || is_command(command, "VM104") {
            if let Some(temperature) = word(code, 'S') {
                self.extruder_temps[filament] = temperature as f32;
            }
        } else if is_command(command, "M109") || is_command(command, "VM109") {
            self.m109(code);
        } else if is_command(command, "M106") {
            if word(code, 'P').is_none_or(|fan| fan as f32 == 1.0) {
                self.fan_speed =
                    word(code, 'S').map_or(100.0, |speed| (100.0_f32 / 255.0) * speed as f32);
            }
        } else if is_command(command, "M107") {
            self.fan_speed = 0.0;
        } else if let Some(value) = dynamics::pressure_advance(command, code, line.raw, self.flavor)
        {
            self.pressure_advance = value;
        }
    }

    /// `process_M109` (`GCodeProcessor.cpp:6671-6689`); `process_VM109` calls it (`:6691-6693`).
    fn m109(&mut self, code: &str) {
        let filament = self.filament;
        if let Some(temperature) = word(code, 'R') {
            let slot = match word(code, 'T') {
                Some(tool) => self.extruder_temps.get_mut(tool as usize),
                None => self.extruder_temps.get_mut(filament),
            };
            if let Some(slot) = slot {
                *slot = temperature as f32;
            }
        } else if let Some(temperature) = word(code, 'S') {
            self.extruder_temps[filament] = temperature as f32;
        }
    }

    pub(super) fn elegoo_purge_temperature(&mut self, physical: usize, temperature: Option<f32>) {
        if self.mode == RecordMode::Full
            && let Some(temperature) = temperature
            && let Some(slot) = self.extruder_temps.get_mut(physical)
        {
            *slot = temperature;
        }
    }

    /// `process_filament_change` (`:5540-5605`) tool-change vertex.
    pub(super) fn tool_change(&mut self, source: usize, filament: usize, position: [f64; 4]) {
        if self.mode == RecordMode::StatsOnly {
            return;
        }
        self.filament = filament;
        if self.mode == RecordMode::Full {
            self.cp_color_current = self.extruder_colors[filament];
        }
        self.store(source, EMoveType::ToolChange, [position; 2], 0.0);
    }

    /// `m_feedrate` after a line's `F` word: linear moves narrow the f32
    /// product directly; the first arc segment round-trips it through
    /// `internal_only_g1_line`'s `(double)feedrate / MMMIN_TO_MMSEC` (`:4703`).
    #[inline(always)]
    pub(super) fn set_feedrate(&mut self, feedrate: f64, arc: bool) {
        if self.mode != RecordMode::Full {
            return;
        }
        self.feedrate = if arc {
            let mmmin = f64::from(MMMIN_TO_MMSEC);
            (feedrate / mmmin * mmmin) as f32
        } else {
            feedrate as f32
        };
    }

    /// `process_G1` from the move-type classification to `store_move_vertex`
    /// (`:3829-3947`, `:4190-4234`).
    #[inline]
    pub(super) fn motion(&mut self, motion: RecordedMotion) -> Option<f64> {
        let RecordedMotion {
            source,
            start,
            end,
            wiping,
            linear,
            seam,
        } = motion;
        let delta: [f64; 4] = std::array::from_fn(|axis| end[axis] - start[axis]);
        let move_type = move_type(wiping, delta);
        let mut end = end;
        if self.mode == RecordMode::StatsOnly {
            let rewritten = if move_type == EMoveType::Extrude {
                self.resolve_extrusion_end(&mut end[2], linear)
            } else {
                None
            };
            if move_type == EMoveType::Travel {
                let delta_xyz =
                    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt() as f32;
                self.total_travel_distance += delta_xyz;
            }
            return rewritten;
        }
        let delta_xyz =
            (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt() as f32;
        self.travel_dist = delta_xyz;
        let rewritten = if move_type == EMoveType::Extrude {
            let rewritten = if self.mode == RecordMode::Full {
                let (volume, rewritten) =
                    self.extrusion_geometry(delta, delta_xyz, &mut end[2], linear);
                self.add_mass(start, end, volume);
                rewritten
            } else {
                self.resolve_extrusion_end(&mut end[2], linear)
            };
            self.correct_options_z();
            rewritten
        } else {
            if move_type == EMoveType::Travel {
                self.total_travel_distance += delta_xyz;
            }
            None
        };
        if let Some(seam) = seam {
            // `set_end_position(0.5f * (new_pos + first) + m_z_offset * UnitZ)`
            // then `store_move_vertex(Seam)` subtracts `m_z_offset` again.
            let z = f64::from(seam[2] + self.z_offset);
            let source = self.last_line_id as usize;
            self.store(
                source,
                EMoveType::Seam,
                [start, [f64::from(seam[0]), f64::from(seam[1]), z, end[3]]],
                delta[3],
            );
            // `set_end_position(curr_pos)` restores the end from a Vec3f
            // (`:5717`, `:5726`), so this move's vertex sees an f32 end XYZ.
            for axis in &mut end[..3] {
                *axis = f64::from(*axis as f32);
            }
        }
        self.store(source, move_type, [start, end], delta[3]);
        rewritten
    }

    /// `store_move_vertex` (`:5630-5718`); `source` is the input line the
    /// vertex reports before the export remap, `[start, end]` are
    /// `m_start_position`/`m_end_position`.
    fn store(
        &mut self,
        source: usize,
        move_type: EMoveType,
        [start, end]: [[f64; 4]; 2],
        delta_extruder: f64,
    ) {
        let offset = self
            .extruder_offsets
            .get(self.filament)
            .copied()
            .unwrap_or_default();
        let z = if self.processing_start_custom_gcode && self.belt_tilt_angle == 0.0 {
            self.first_layer_height
        } else {
            (end[2] - f64::from(self.z_offset)) as f32
        };
        let position = [
            (end[0] + self.position_origin[0]) as f32 + offset[0],
            (end[1] + self.position_origin[1]) as f32 + offset[1],
            z,
        ];
        if self.mode == RecordMode::CacheOnly {
            self.options_z.push_cache_move(position, move_type);
            return;
        }
        let [acceleration, jerk] = self.machine.sample(move_type, start, end);
        self.last_line_id = source as u32;
        let vertex = MoveVertex {
            gcode_id: source as u32,
            move_type,
            extrusion_role: self.role,
            extruder_id: self.filament as u8,
            cp_color_id: self.cp_color_current,
            position,
            delta_extruder: delta_extruder as f32,
            feedrate: self.feedrate,
            width: self.width,
            height: self.height,
            mm3_per_mm: self.mm3_per_mm,
            travel_dist: self.travel_dist,
            fan_speed: self.fan_speed,
            temperature: self.extruder_temps[self.filament],
            pressure_advance: self.pressure_advance,
            acceleration,
            jerk,
            actual_feedrate: 0.0,
            time: 0.0,
            layer_id: self.layer_id.max(1) - 1,
            internal_only: false,
            print_z: self.print_z,
        };
        self.options_z.vertex(&vertex);
        self.moves.push(vertex);
    }

    pub(super) fn move_count(&self) -> usize {
        self.moves.len()
    }

    pub(super) fn moves(&self) -> &crate::gcode_processor::ChunkedMoves {
        &self.moves
    }

    pub(super) fn set_position_origin(&mut self, origin: [f64; 2]) {
        self.position_origin = origin;
    }

    pub(super) fn tag_changes(&self) -> &[TagChange] {
        &self.tag_changes
    }

    /// `finalize` wipe sizes (`:2689-2695`); `gcode_id` moves from processor
    /// input lines onto the exported file's 1-based lines
    /// (`ExportLines::synchronize_moves`, `:951-960`).
    pub(super) fn finish(mut self, map_line: impl Fn(u32) -> u32) -> GCodeProcessorResult {
        self.flush_color_change_volume();
        for vertex in &mut self.moves {
            if vertex.move_type == EMoveType::Wipe {
                vertex.width = WIPE_WIDTH;
                vertex.height = WIPE_HEIGHT;
            }
            if vertex.gcode_id != 0 {
                // `m_last_line_id = m_line_id + 1` for the marker vertices
                // (`:5664-5666`).
                let marker = matches!(
                    vertex.move_type,
                    EMoveType::ColorChange | EMoveType::PausePrint | EMoveType::CustomGCode
                );
                vertex.gcode_id = map_line(vertex.gcode_id) + u32::from(marker);
            }
        }
        GCodeProcessorResult {
            moves: self.moves,
            object_masses: self.masses,
            custom_gcode_per_print_z: self.custom_gcode_per_print_z,
            print_statistics: crate::PrintEstimatedStatistics {
                volumes_per_color_change: self.color_change_volumes,
                ..Default::default()
            },
            spiral_vase_mode: self.spiral_vase_mode,
            belt_tilt_angle: self.belt_tilt_angle,
            belt_z_origin: self.belt_z_origin,
            ..Default::default()
        }
    }
}
