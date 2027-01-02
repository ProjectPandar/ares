//! Builds `MotionOptions` from the resolved project configuration
//! (`GCodeWriter::apply_print_config` equivalents).

mod context;
mod fields;
mod region;
mod retraction;
mod scarf;

use super::MotionOptions;

/// The heads that a filament's settings come from. They differ while a
/// per-layer plan moves the filament without a filament change.
#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct HeadSlots {
    /// `GCode::get_nozzle_config_index` (`GCode.cpp:5083`).
    pub(in crate::project_slice::gcode_emit) process: usize,
    /// `GCode::get_filament_config_index` (`GCode.cpp:5067`).
    pub(in crate::project_slice::gcode_emit) filament: usize,
    /// `Extruder::m_config_index` (`Extruder.cpp:25,31-35`).
    pub(in crate::project_slice::gcode_emit) extruder: usize,
    /// `Extruder::extruder_id` (`Extruder.cpp:39-46`).
    pub(in crate::project_slice::gcode_emit) live: usize,
    /// `GCodeWriter::m_cached_extruder_idx` (`GCodeWriter.cpp:810,1674`).
    pub(in crate::project_slice::gcode_emit) travel: usize,
}

pub(in crate::project_slice::gcode_emit) struct RegionApply<'a> {
    pub(in crate::project_slice::gcode_emit) full: &'a crate::options::ProjectSettings,
    pub(in crate::project_slice::gcode_emit) current: Option<&'a crate::RegionOptions>,
    pub(in crate::project_slice::gcode_emit) wipe_travel_speed: f64,
    pub(in crate::project_slice::gcode_emit) nozzle: f64,
    pub(in crate::project_slice::gcode_emit) calibration: Option<crate::CalibParams>,
}

impl MotionOptions {
    pub(in crate::project_slice::gcode_emit) fn from_traversal(
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
        filament: usize,
        heads: HeadSlots,
    ) -> Self {
        let mut options = fields::assemble(traversal, context::prelude(traversal, filament, heads));
        options.apply_calibration(traversal.calibration.clone());
        options
    }

    pub(in crate::project_slice::gcode_emit) fn apply_object(
        &mut self,
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
        object: Option<&crate::project::effective_config::types::ResolvedProjectObject>,
    ) {
        fields::object::apply(
            self,
            &traversal.resolved.views.full,
            &traversal.resolved.views.runtime_gcode,
            object,
            self.nozzle_config_index,
        );
        self.apply_calibration(traversal.calibration.clone());
    }

    /// `GCode.cpp:6136/6163`: re-apply the whole region config before
    /// emitting that region's perimeter/infill entities — the same
    /// `region::apply` the initial build runs for the first region.
    pub(in crate::project_slice::gcode_emit) fn apply_region(&mut self, args: RegionApply<'_>) {
        region::apply(
            self,
            args.full,
            args.current,
            args.wipe_travel_speed,
            args.nozzle,
        );
        self.apply_calibration(args.calibration);
    }
}
