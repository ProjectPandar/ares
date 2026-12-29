// Ports the used filament data of AGPL-licensed OrcaSlicer
// `src/slic3r/GUI/GCodeViewer.cpp` `render_legend` for the ColorPrint view
// and the Feature Type legend statistics.

use crate::{Color, MoveType};
#[cfg(feature = "ares-core-convert")]
use crate::{
    DUMMY_COLOR_WITH_ALPHA, ViewerImpl,
    convert::{move_type, role},
};
#[cfg(feature = "ares-core-convert")]
use ares_core::gcode_processor::{EMoveType, GCodeProcessorResult};

/// `displayed_columns` in header order (`GCodeViewer.cpp:3749-3767`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilamentColumn {
    Model,
    Support,
    Flushed,
    Tower,
    Total,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilamentRow {
    pub extruder_id: u8,
    pub color: Color,
    /// mm³ for each displayed volume column (Total is computed after unit conversion).
    pub volumes: Vec<f64>,
}

/// `used_filament_per_role` as `(meters, grams)` keyed by libvgcode role id
/// (`GCodeViewer.cpp:4370-4378`).
#[derive(Clone, Debug, PartialEq)]
pub struct RoleUsage {
    pub role_id: u8,
    pub meters: f64,
    pub grams: f64,
}

/// Values the Feature Type and Filament legends take from GCodeProcessor and
/// `GCodeViewer::load_as_gcode` (`GCodeViewer.cpp:1713-1731,4612-4617,4724-4752,
/// 5086-5106`).
#[derive(Clone, Debug, PartialEq)]
pub struct LegendStats {
    pub role_usages: Vec<RoleUsage>,
    pub move_type_times: [f32; MoveType::COUNT],
    pub move_type_distances: [f32; MoveType::COUNT],
    pub total_travel_distance: f32,
    pub total_travel_moves: usize,
    pub total_filament_changes: usize,
    pub total_extruder_changes: usize,
    pub total_filament_load_time: f32,
    pub total_filament_unload_time: f32,
    pub total_tool_change_time: f32,
    pub total_seam_gap_distance: f32,
    pub total_seam_scarf_distance: f32,
}

impl Default for LegendStats {
    fn default() -> Self {
        Self {
            role_usages: Vec::new(),
            move_type_times: [0.0; MoveType::COUNT],
            move_type_distances: [0.0; MoveType::COUNT],
            total_travel_distance: 0.0,
            total_travel_moves: 0,
            total_filament_changes: 0,
            total_extruder_changes: 0,
            total_filament_load_time: 0.0,
            total_filament_unload_time: 0.0,
            total_tool_change_time: 0.0,
            total_seam_gap_distance: 0.0,
            total_seam_scarf_distance: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilamentLegend {
    pub columns: Vec<FilamentColumn>,
    pub rows: Vec<FilamentRow>,
    /// GCodeProcessorResult metadata for display-only m/g conversion.
    pub filament_diameters: Vec<f32>,
    pub filament_densities: Vec<f32>,
    pub filament_colors: Vec<Color>,
    pub model_volumes: Vec<f64>,
    pub support_volumes: Vec<f64>,
    pub flushed_volumes: Vec<f64>,
    pub tower_volumes: Vec<f64>,
    pub stats: LegendStats,
}

/// The ColorPrint legend of `render_legend` (`GCodeViewer.cpp:3563-3625,
/// 3749-3767, 4044-4094`) and the Feature Type legend statistics. Dense
/// statistics omit a bucket with zero volume, matching
/// `UsedFilaments::process_*_cache` (`GCodeProcessor.cpp:1558-1600`).
/// Unit conversion and formatting belong to the display layer.
#[cfg(feature = "ares-core-convert")]
pub fn filament_legend(viewer: &ViewerImpl, result: &GCodeProcessorResult) -> FilamentLegend {
    let statistics = &result.print_statistics;
    let used = viewer.get_used_extruders_ids();
    let shown: Vec<_> = [
        (
            FilamentColumn::Model,
            &statistics.model_volumes_per_extruder,
        ),
        (
            FilamentColumn::Support,
            &statistics.support_volumes_per_extruder,
        ),
        (FilamentColumn::Flushed, &statistics.flush_per_filament),
        (
            FilamentColumn::Tower,
            &statistics.wipe_tower_volumes_per_extruder,
        ),
    ]
    .into_iter()
    .filter(|(_, volumes)| {
        used.iter()
            .any(|&id| volumes.get(usize::from(id)).is_some_and(|v| *v != 0.0))
    })
    .collect();
    let mut columns: Vec<_> = shown.iter().map(|(column, _)| *column).collect();
    if columns
        .iter()
        .any(|column| *column != FilamentColumn::Model)
    {
        columns.push(FilamentColumn::Total);
    }
    let rows = used
        .into_iter()
        .map(|id| {
            let color = viewer
                .get_tool_colors()
                .get(usize::from(id))
                .copied()
                .unwrap_or(DUMMY_COLOR_WITH_ALPHA);
            FilamentRow {
                extruder_id: id,
                color: [color[0], color[1], color[2]],
                volumes: shown
                    .iter()
                    .map(|(_, volumes)| volumes.get(usize::from(id)).copied().unwrap_or_default())
                    .collect(),
            }
        })
        .collect();
    let mut move_type_times = [0.0_f32; MoveType::COUNT];
    let mut move_type_distances = [0.0_f32; MoveType::COUNT];
    for movement in result.moves.iter() {
        if movement.internal_only {
            continue;
        }
        let index = move_type(movement.move_type).index();
        move_type_times[index] += movement.time;
        if matches!(
            movement.move_type,
            EMoveType::Retract | EMoveType::Unretract
        ) {
            move_type_distances[index] += movement.delta_extruder.abs();
        } else {
            move_type_distances[index] += movement.travel_dist;
        }
    }
    let role_usages = statistics
        .used_filaments_per_role
        .iter()
        .map(|(extrusion_role, (meters, grams))| RoleUsage {
            role_id: role(*extrusion_role) as u8,
            meters: *meters,
            grams: *grams,
        })
        .collect();
    FilamentLegend {
        columns,
        rows,
        filament_diameters: result.filament_diameters.clone(),
        filament_densities: result.filament_densities.clone(),
        filament_colors: viewer
            .get_tool_colors()
            .iter()
            .map(|color| [color[0], color[1], color[2]])
            .collect(),
        model_volumes: statistics.model_volumes_per_extruder.clone(),
        support_volumes: statistics.support_volumes_per_extruder.clone(),
        flushed_volumes: statistics.flush_per_filament.clone(),
        tower_volumes: statistics.wipe_tower_volumes_per_extruder.clone(),
        stats: LegendStats {
            role_usages,
            move_type_times,
            move_type_distances,
            total_travel_distance: statistics.total_travel_distance,
            total_travel_moves: statistics.total_travel_moves,
            total_filament_changes: statistics.total_filament_changes,
            total_extruder_changes: statistics.total_extruder_changes,
            total_filament_load_time: statistics.total_filament_load_time,
            total_filament_unload_time: statistics.total_filament_unload_time,
            total_tool_change_time: statistics.total_tool_change_time,
            total_seam_gap_distance: statistics.total_seam_gap_distance,
            total_seam_scarf_distance: statistics.total_seam_scarf_distance,
        },
    }
}
