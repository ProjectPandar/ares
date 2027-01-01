//! Public `GCodeProcessorResult` move data (`GCodeProcessor.hpp:30-44`
//! `EMoveType`, `:184-218` `MoveVertex`), recorded by the processor pass
//! that also stamps the exported G-code.

mod archive;
mod chunked_moves;
mod object_mass;
pub(crate) mod post_export;
pub(crate) mod printable_area;
mod statistics;
pub(crate) use archive::{
    FilamentInfo, FilamentNozzles, LayerFilaments, MixedFilamentInfo, PlateInstance,
    SliceInfoVectors, SliceNozzle,
};
pub use archive::{SlicedArchive, SlicedArchiveObject, WindowSliceSnapshot};
pub use chunked_moves::ChunkedMoves;
pub(crate) use object_mass::mul_vec3;
pub use object_mass::{MassBox, MassLocation, ObjectMass, ObjectMassSum};
pub use statistics::GCodeStatistics;

use std::collections::BTreeMap;

use crate::ExtrusionRole;
pub use crate::project_slice::gcode_emit::processor::process_gcode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum EMoveType {
    Noop,
    Retract,
    Unretract,
    Seam,
    ToolChange,
    ColorChange,
    PausePrint,
    CustomGCode,
    Travel,
    Wipe,
    Extrude,
}

/// Upstream `GCodeProcessorResult::MoveVertex` restricted to the fields this
/// slice records; `time` is the normal-mode `time[0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveVertex {
    /// 1-based line of the exported G-code (`m_last_line_id`).
    pub gcode_id: u32,
    pub move_type: EMoveType,
    pub extrusion_role: ExtrusionRole,
    pub extruder_id: u8,
    pub cp_color_id: u8,
    pub position: [f32; 3],
    pub delta_extruder: f32,
    pub feedrate: f32,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f32,
    pub travel_dist: f32,
    pub fan_speed: f32,
    pub temperature: f32,
    /// ORCA preview attributes (`GCodeProcessor.hpp:194-217`), Normal mode.
    pub pressure_advance: f32,
    pub acceleration: f32,
    pub jerk: f32,
    /// Normal-mode planner speed (`GCodeProcessor.hpp:194`, mm/s).
    pub actual_feedrate: f32,
    pub time: f32,
    pub layer_id: u32,
    /// Actual-speed vertex inserted by `calculate_time` (`:5962-5997`).
    pub internal_only: bool,
    /// `MoveVertex::print_z` (`GCodeProcessor.hpp:266`) from `;Z:` / `; Z_HEIGHT:`.
    pub print_z: f32,
}

impl Default for MoveVertex {
    /// The dummy first move (`GCodeProcessor::initialize_result_moves`).
    fn default() -> Self {
        Self {
            gcode_id: 0,
            move_type: EMoveType::Noop,
            extrusion_role: ExtrusionRole::None,
            extruder_id: 0,
            cp_color_id: 0,
            position: [0.0; 3],
            delta_extruder: 0.0,
            feedrate: 0.0,
            width: 0.0,
            height: 0.0,
            mm3_per_mm: 0.0,
            travel_dist: 0.0,
            fan_speed: 0.0,
            temperature: 0.0,
            pressure_advance: 0.0,
            acceleration: 0.0,
            jerk: 0.0,
            actual_feedrate: 0.0,
            time: 0.0,
            layer_id: 0,
            internal_only: false,
            print_z: 0.0,
        }
    }
}

/// `GCodeProcessorResult::print_statistics` — the extruded-volume
/// buckets the viewer's Filament/ColorPrint legend reads
/// (`GCodeProcessor.hpp:46-78`, `UsedFilaments::process_*_cache`,
/// `GCodeProcessor.cpp:3895-3911, 5931-5944, 6031-6037`). Volumes are
/// mm³ dense-indexed by filament id (zero for unused filaments);
/// upstream's sparse `std::map` is equivalent because every legend
/// lookup probes `find(id)`.
///
/// `total_used_filament` is `PrintStatistics::total_used_filament`
/// (`GCode.cpp:1914-1937`): Σ volume / (π·(d/2)²) in mm.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct PrintEstimatedStatistics {
    /// Nonzero chronological model caches (`GCodeProcessor.cpp:1549-1555`).
    pub volumes_per_color_change: Vec<f64>,
    /// `UsedFilaments::filaments_per_role`: meters and grams by extrusion
    /// role (`GCodeProcessor.cpp:1621-1639,6036`).
    pub used_filaments_per_role: std::collections::BTreeMap<ExtrusionRole, (f64, f64)>,
    /// `UsedFilaments::model_volumes_per_filament` →
    /// `model_volumes_per_extruder`.
    pub model_volumes_per_extruder: Vec<f64>,
    /// `UsedFilaments::wipe_tower_volumes_per_filament` →
    /// `wipe_tower_volumes_per_extruder`.
    pub wipe_tower_volumes_per_extruder: Vec<f64>,
    /// `UsedFilaments::support_volumes_per_filament` →
    /// `support_volumes_per_extruder`.
    pub support_volumes_per_extruder: Vec<f64>,
    /// `UsedFilaments::total_volumes_per_filament` →
    /// `total_volumes_per_extruder`.
    pub total_volumes_per_extruder: Vec<f64>,
    /// `UsedFilaments::flush_per_filament` → `flush_per_filament`.
    pub flush_per_filament: Vec<f64>,
    /// `PrintStatistics::total_used_filament` (mm).
    pub total_used_filament: f64,
    /// `modes[Normal].time`: double machine time returned without narrowing
    /// (`GCodeProcessor.hpp:96,843`, `GCodeProcessor.cpp:4032-4034`).
    pub normal_time: f64,
    /// `modes[Normal].prepare_time`: f32 sum of the `flags.prepare_stage`
    /// block times (`GCodeProcessor.cpp:475-476`), copied by
    /// `update_estimated_times_stats` (`:6016-6022`).
    pub normal_prepare_time: f32,
    pub total_travel_distance: f32,
    pub total_filament_changes: usize,
    pub total_extruder_changes: usize,
    pub total_filament_load_time: f32,
    pub total_filament_unload_time: f32,
    pub total_tool_change_time: f32,
    pub total_travel_moves: usize,
    pub total_seam_gap_distance: f32,
    pub total_seam_scarf_distance: f32,
}

/// `CustomGCode::Type` (`CustomGCode.hpp:14-22`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[repr(u8)]
pub enum CustomGCodeType {
    ColorChange,
    PausePrint,
    ToolChange,
    Template,
    Custom,
    Unknown,
}

impl CustomGCodeType {
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::ColorChange => 0,
            Self::PausePrint => 1,
            Self::ToolChange => 2,
            Self::Template => 3,
            Self::Custom => 4,
            Self::Unknown => 5,
        }
    }
}

/// Processor custom event (`CustomGCode.hpp:24-43`), with one-based tool id.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct CustomGCodeItem {
    pub print_z: f64,
    pub kind: CustomGCodeType,
    #[serde(skip)]
    pub raw_kind: i32,
    pub extruder: i32,
    pub color: String,
    pub extra: String,
}

/// Normal-mode `get_custom_gcode_times` (GCodeProcessor.cpp:2737-2750).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct CustomGCodeTime {
    pub kind: CustomGCodeType,
    pub duration: f32,
    pub remaining: f32,
}

/// `ConflictResult` from `Print::process`, attached after export (`Print.cpp:4020`).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathConflict {
    pub object_names: [String; 2],
    pub bottom_z_mm: f32,
}

/// `GCodeProcessor.hpp:176-185` `GCodeCheckResult`: bit meanings match the original
/// `error_code` (bit 0 multi-extruder printable area, bit 1 multi-extruder printable height,
/// bit 2 plate printable area, bit 3 plate printable height, bit 11 printed-mass limit).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GCodeCheckResult {
    pub error_code: u32,
    /// `extruder_id (0-based) -> [(filament_id (0-based), object_label_id)]`.
    pub print_area_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
    /// `extruder_id (0-based) -> [(filament_id (0-based), object_label_id)]`.
    pub print_height_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
    /// `GCodeViewer::is_contained_in_bed` / `BuildVolume::all_paths_inside` result, with the
    /// original ToolpathOutside height guard already applied.
    pub toolpath_outside: bool,
    /// `GLCanvas3D.cpp:12325` ToolHeightOutside condition.
    pub tool_height_outside: bool,
    /// First-layer filament ids whose selected bed has first-layer temperature 0
    /// (`GCode.cpp:3010-3021`, `FilamentUnPrintableOnFirstLayer`).
    pub filament_printable_conflict: Vec<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct FilamentChangeStats {
    pub filament_flush_weight: i32,
    pub flush_filament_change_count: i32,
    pub filament_change_count: i32,
}

impl std::ops::AddAssign for FilamentChangeStats {
    fn add_assign(&mut self, other: Self) {
        self.filament_flush_weight += other.filament_flush_weight;
        self.flush_filament_change_count += other.flush_filament_change_count;
        self.filament_change_count += other.filament_change_count;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct FilamentChangeStatsSet {
    pub single: FilamentChangeStats,
    pub best: FilamentChangeStats,
    pub curr: FilamentChangeStats,
}

impl std::ops::AddAssign for FilamentChangeStatsSet {
    fn add_assign(&mut self, other: Self) {
        self.single += other.single;
        self.best += other.best;
        self.curr += other.curr;
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct GCodeSettingsIds {
    pub printer: String,
    pub print: String,
    pub filament: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GCodeProcessorResult {
    /// `GCodeProcessorResult::gcode_check_result` (`GCodeProcessor.hpp:178-185`).
    pub gcode_check_result: GCodeCheckResult,
    /// `Print::get_filament_maps()` at the end of the slice: 1-based nozzle per filament.
    pub filament_map: Vec<i32>,
    /// `Print::statistics_by_extruder()` (`Print.hpp:1027-1035`): single,
    /// best-for-flush and current grouping change statistics.
    pub filament_change_stats: FilamentChangeStatsSet,
    /// `GCodeProcessorResult::settings_ids` (`GCodeProcessor.hpp:224-236`).
    pub settings_ids: GCodeSettingsIds,
    /// `GCodeProcessorResult::bed_type` (`GCodeProcessor.hpp:426`): the loaded
    /// settings' `curr_bed_type` (`GCodeProcessor.cpp:3779-3781`).
    pub bed_type: crate::ProjectBedType,
    pub moves: ChunkedMoves,
    pub path_conflict: Option<PathConflict>,
    pub spiral_vase_mode: bool,
    /// `GCodeProcessorResult::custom_gcode_per_print_z` (`:260`).
    pub custom_gcode_per_print_z: Vec<CustomGCodeItem>,
    /// Normal-mode `PrintEstimatedStatistics::Mode::custom_gcode_times`.
    pub custom_gcode_times: Vec<CustomGCodeTime>,
    /// `GCodeProcessorResult::print_statistics` (`GCodeProcessor.hpp:118`).
    pub print_statistics: PrintEstimatedStatistics,
    /// Normal-mode estimate of blocks on layer 1 (`GCodeProcessor.cpp:654–655,4016`).
    pub initial_layer_time: f32,
    pub bed_temperature_too_high: bool,
    pub nozzle_hrc_too_low: bool,
    pub traditional_timelapse_unsupported: bool,
    /// `GCode::m_timelapse_warning_code` (`GCode.cpp:2987-2997`,
    /// `bbs_3mf.hpp:129`): bit 0 spiral vase, bit 1 by-object printing,
    /// bit 2 smooth timelapse without a prime tower, each on the
    /// effective settings the plate sliced with.
    pub timelapse_warning_code: u8,
    /// `GCodeProcessorResult::extruder_colors` — `filament_colour`
    /// config values, padded to `filaments_count` and defaulted to
    /// `#FF8000` (`GCodeProcessor::apply_config`,
    /// `GCodeProcessor.cpp:2321-2343`).
    pub extruder_colors: Vec<String>,
    /// `GCodeProcessorResult::filament_diameters` (`GCodeProcessor.hpp:252`).
    pub filament_diameters: Vec<f32>,
    /// `GCodeProcessorResult::filament_densities` (`GCodeProcessor.hpp:254`).
    pub filament_densities: Vec<f32>,
    pub filament_costs: Vec<f32>,
    /// `GCodeProcessorResult::plate_mass` (`GCodeProcessor.hpp:335`).
    pub plate_mass: ObjectMass,
    /// One per object instance (`GCodeProcessor.hpp:337`).
    pub object_masses: Vec<ObjectMass>,
    /// One per connected body of an instance of several (`GCodeProcessor.hpp:338`).
    pub body_masses: Vec<ObjectMass>,
    /// One per object instance, of its supports and raft (`GCodeProcessor.hpp:340`).
    pub support_masses: Vec<ObjectMass>,
    /// `GCodeProcessorResult::limit_filament_maps`: physical and geometric
    /// restrictions per filament slot (`GCodeProcessor.cpp:2938-3121`).
    pub limit_filament_maps: Vec<u64>,
    /// Belt back-transform used by `GCodeViewer::load_as_gcode` for the
    /// viewer's mass copies (`GCodeViewer.cpp:1531-1535`).
    pub belt_view_transform: Option<crate::Transform3d>,
    /// `GCodeProcessorResult::belt_tilt_angle` (`GCodeProcessor.hpp:369-371`):
    /// absolute `belt_slice_rotation_angle` header value, or zero without one.
    pub belt_tilt_angle: f32,
    /// `GCodeProcessorResult::belt_z_origin` (`GCodeProcessor.hpp:376`):
    /// belt machine-Z origin left by a `G92 Z` after the belt header.
    pub belt_z_origin: f32,
    /// Exclusion-volume path check result (`GCodeProcessor.hpp:343-356`).
    pub exclusion_volume_path_checked: bool,
    pub exclusion_volume_path_conflict: bool,
    pub exclusion_volume_travel_conflict: bool,
    pub exclusion_volume_extrusion_conflict: bool,
    pub exclusion_volume_other_motion_conflict: bool,
    pub exclusion_volume_conflict_gcode_id: u32,
    pub exclusion_volume_conflict_move_id: usize,
    pub exclusion_volume_conflict_move_type: EMoveType,
    pub exclusion_volume_conflict_extruder_id: i32,
    pub exclusion_volume_conflict_region_id: usize,
    pub exclusion_volume_conflict_used_unknown_z: bool,
}

impl GCodeProcessorResult {
    /// The `filament_diameters`/`filament_densities` slice of
    /// `GCodeProcessor::apply_config`: both are sized to
    /// `filament_count = filament_diameter.size()` (`GCodeProcessor.cpp:2033,
    /// 2054-2056`) and slot `i` reads `get_at(i)` as float (`:2081, 2083`),
    /// which falls back to the first value (`Config.hpp:624-628`). The
    /// `reset()` defaults (`:1672-1674`) are always overwritten here, so a
    /// key missing from the config reads its `PrintConfig` default instead
    /// (`filament_diameter` `{ 1.75 }`, `filament_density` `{ 0. }`,
    /// `PrintConfig.cpp:2606-2611, 2864-2870`), as resolved by the options.
    pub(crate) fn apply_filament_config(&mut self, filament: &crate::FilamentGCodeSourceOptions) {
        let diameters = &filament.filament_diameter.0;
        let densities = &filament.filament_density.0;
        let get_at =
            |values: &[crate::OrcaFloat], id: usize| values.get(id).unwrap_or(&values[0]).0 as f32;
        self.filament_diameters = (0..diameters.len())
            .map(|id| get_at(diameters, id))
            .collect();
        self.filament_densities = (0..diameters.len())
            .map(|id| get_at(densities, id))
            .collect();
        self.filament_costs = (0..diameters.len())
            .map(|id| get_at(&filament.filament_cost.0, id))
            .collect();
    }
}

/// The `PrintStatistics` totals (`Print.hpp:789-816`) that
/// `DoExport::update_print_estimated_stats` writes after
/// `GCodeProcessor::finalize` (`GCode.cpp:1904-1940, 2176`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct PrintStatistics {
    /// mm³, every `total_volumes_per_extruder` entry.
    pub total_extruded_volume: f64,
    /// mm, writer extruders only.
    pub total_used_filament: f64,
    /// g, writer extruders only.
    pub total_weight: f64,
    /// Filament cost of writer extruders plus `time_cost` per normal-mode hour.
    pub total_cost: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessedGCode {
    pub gcode: Vec<u8>,
    /// PrintObject step warnings from the slice, not GCodeProcessor data.
    pub warnings: Vec<crate::PrintWarning>,
    /// `Print::validate` warnings from the slice, in report order.
    pub validation_warnings: Vec<crate::ValidationWarning>,
    pub result: GCodeProcessorResult,
    /// `Print::print_statistics()` after export.
    pub print_statistics: PrintStatistics,
    pub archive: Option<SlicedArchive>,
    /// The generated tower's real footprint leaves the printable area
    /// (`GLVolumeCollection::check_wipe_tower_outside_state`, `3DScene.cpp:1408-1440`).
    pub prime_tower_outside: bool,
}
