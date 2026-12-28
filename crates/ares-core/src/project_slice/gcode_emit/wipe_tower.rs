//! `Print::has_wipe_tower` and `Print::wipe_tower_type` activation.

mod compacted_clearance;
mod data;
mod emit;
pub(crate) mod estimate;
mod extents;
mod fake;
pub(super) use data::Data;
pub(super) use extents::Print as PrintExtents;
mod filament;
mod finish_layer;
mod generate;
mod generator;
mod integration;
mod interface_temperature;
mod last_position;
pub(super) use integration::Integration;
mod geometry;
mod occupancy;
mod parking;
mod plan;
mod planning;
mod plugin;
pub(super) use plugin::observe;
pub use plugin::{
    ConventionalWipeTower, ObservedWipeTower, WipeTowerExtrusion, WipeTowerToolLayer,
    WipeTowerTransition,
};
mod prepare;
pub(super) use prepare::prepare;
mod postprocess;
mod prime;
mod result;
mod route;
mod runtime;
mod sparse_combination;
mod type1;
pub(super) use runtime::{finalize, initialize, tool_change};
mod tool_change;
mod tower_gap;
mod unload;
mod wait_position;
pub(super) use wait_position::insert as insert_wait_position;
mod wipe;
mod writer;

pub(super) const TOOLCHANGE_MISMATCH: &str =
    "Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it didn't expect.";
pub(super) const MISSING_TOWER_RESULT: &str =
    "Wipe tower generation failed, possibly due to empty first layer.";

pub(super) fn slicing_error(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    message: &str,
) -> crate::SliceError {
    crate::SliceError::slicing(
        &traversal.resolved.views.full,
        traversal.project.first_plate_id(),
        message,
        true,
    )
}

/// `WipeTower2::wait_for_temp_enabled` (`WipeTower2.cpp:1038–1043`).
pub(super) fn wait_for_temp_enabled(settings: &crate::ProjectSettings) -> bool {
    settings.printer.remaining.wait_for_temp_on_wipe_tower.0
        && !settings.printer.gcode.single_extruder_multi_material.0
}

/// `GCode/WipeTower.cpp:53–57`: effective sparse-skipping eligibility.
pub(crate) fn sparse_layers_skipped(settings: &crate::ProjectSettings) -> bool {
    settings.process.gcode.wipe_tower_no_sparse_layers.0
        && settings.process.print.timelapse_type != crate::ProcessTimelapseType::Smooth
        && !settings.process.gcode.enable_wrapping_detection.0
}

/// `wipe_tower_x.get_at(plate_idx)`, `wipe_tower_y.get_at(plate_idx)`: the sliced plate's stored
/// tower position (`GCode.cpp:7270`, `GCode/WipeTower2.cpp:1046` at v2.5.0-beta `345efec64`);
/// `get_at` takes entry 0 past the end.
pub(super) fn plate_position(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
) -> [f64; 2] {
    let print = &traversal.resolved.views.full.project.print;
    let plate = traversal.project.current_plate_index();
    let at = |values: &[crate::OrcaFloat]| values.get(plate).unwrap_or(&values[0]).0;
    [at(&print.wipe_tower_x.0), at(&print.wipe_tower_y.0)]
}

pub(super) fn requested(
    settings: &crate::ProjectSettings,
    bbl: bool,
) -> Option<crate::WipeTowerType> {
    let enabled = crate::project::effective_config::usage::has_wipe_tower(
        settings,
        settings.filament.gcode.filament_diameter.0.len(),
    );
    enabled.then_some(if bbl {
        crate::WipeTowerType::Type1
    } else {
        settings.printer.gcode.wipe_tower_type
    })
}
