use crate::VertexBuffers;
use ares_vgcode::{Color, FilamentLegend, LegendStats};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// ares-vgcode `FilamentLegend`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilamentLegendView<'a> {
    columns: Vec<String>,
    rows: Vec<FilamentRowView<'a>>,
    filament_diameters: &'a [f32],
    filament_densities: &'a [f32],
    filament_colors: &'a [Color],
    model_volumes: &'a [f64],
    support_volumes: &'a [f64],
    flushed_volumes: &'a [f64],
    tower_volumes: &'a [f64],
    stats: LegendStatsView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilamentRowView<'a> {
    extruder_id: u8,
    color: Color,
    volumes: &'a [f64],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoleUsageView {
    role_id: u8,
    meters: f64,
    grams: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LegendStatsView {
    role_usages: Vec<RoleUsageView>,
    move_type_times: Vec<f32>,
    move_type_distances: Vec<f32>,
    total_travel_distance: f32,
    total_travel_moves: usize,
    total_filament_changes: usize,
    total_extruder_changes: usize,
    total_filament_load_time: f32,
    total_filament_unload_time: f32,
    total_tool_change_time: f32,
    total_seam_gap_distance: f32,
    total_seam_scarf_distance: f32,
}

impl From<&LegendStats> for LegendStatsView {
    fn from(stats: &LegendStats) -> Self {
        Self {
            role_usages: stats
                .role_usages
                .iter()
                .map(|usage| RoleUsageView {
                    role_id: usage.role_id,
                    meters: usage.meters,
                    grams: usage.grams,
                })
                .collect(),
            move_type_times: stats.move_type_times.to_vec(),
            move_type_distances: stats.move_type_distances.to_vec(),
            total_travel_distance: stats.total_travel_distance,
            total_travel_moves: stats.total_travel_moves,
            total_filament_changes: stats.total_filament_changes,
            total_extruder_changes: stats.total_extruder_changes,
            total_filament_load_time: stats.total_filament_load_time,
            total_filament_unload_time: stats.total_filament_unload_time,
            total_tool_change_time: stats.total_tool_change_time,
            total_seam_gap_distance: stats.total_seam_gap_distance,
            total_seam_scarf_distance: stats.total_seam_scarf_distance,
        }
    }
}

impl<'a> From<&'a FilamentLegend> for FilamentLegendView<'a> {
    fn from(legend: &'a FilamentLegend) -> Self {
        Self {
            columns: legend
                .columns
                .iter()
                .map(|column| format!("{column:?}"))
                .collect(),
            rows: legend
                .rows
                .iter()
                .map(|row| FilamentRowView {
                    extruder_id: row.extruder_id,
                    color: row.color,
                    volumes: &row.volumes,
                })
                .collect(),
            filament_diameters: &legend.filament_diameters,
            filament_densities: &legend.filament_densities,
            filament_colors: &legend.filament_colors,
            model_volumes: &legend.model_volumes,
            support_volumes: &legend.support_volumes,
            flushed_volumes: &legend.flushed_volumes,
            tower_volumes: &legend.tower_volumes,
            stats: LegendStatsView::from(&legend.stats),
        }
    }
}

#[wasm_bindgen]
impl VertexBuffers {
    /// ColorPrint legend columns, used extruders, mm³ volumes, filament
    /// metadata and Feature Type/Travel/option legend totals from ares-vgcode,
    /// without unit conversion or formatting.
    #[wasm_bindgen(js_name = filamentLegend)]
    pub fn filament_legend(&self) -> Result<String, JsError> {
        serde_json::to_string(&FilamentLegendView::from(&self.filament_legend))
            .map_err(|error| JsError::new(&error.to_string()))
    }
}
