use super::EmitState;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

impl EmitState {
    /// `GCode.cpp:6653`: apply only the object-scoped part of current
    /// `m_config`; region fields keep the previous layer's last region.
    pub(in crate::project_slice::gcode_emit) fn apply_object_only(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        object_index: usize,
    ) {
        let (resolved, _) = traversal.print_object_config(object_index);
        self.apply_resolved_object(traversal, resolved);
    }

    pub(in crate::project_slice::gcode_emit) fn apply_resolved_object(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        resolved: &crate::project::effective_config::types::ResolvedProjectObject,
    ) {
        self.motion_object = Some(resolved.source_object_index);
        self.options.apply_object(traversal, Some(resolved));
        self.current_brim_flow_ratio = resolved.object.brim_flow_ratio.0;
        self.current_support_speed
            .clone_from(&resolved.object.support_speed);
    }

    /// `GCode.cpp:7627-7628,7861-7862`: reset region fields to the
    /// default region, then apply this instance's object config.
    pub(in crate::project_slice::gcode_emit) fn apply_object_config(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        object_index: usize,
    ) {
        self.reset_region(traversal);
        self.apply_object_only(traversal, object_index);
    }

    /// `GCode.cpp:6043-6044,6268-6269,7627`: default region config apply.
    pub(in crate::project_slice::gcode_emit) fn reset_region(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
    ) {
        let full = &traversal.resolved.views.full;
        let wipe_travel_speed = traversal
            .resolved
            .views
            .runtime_gcode
            .travel_speed
            .get_at(self.options.nozzle_config_index);
        self.options.apply_region(
            crate::project_slice::gcode_emit::motion::options::RegionApply {
                full,
                current: None,
                wipe_travel_speed,
                nozzle: self.options.nozzle_diameter,
                calibration: traversal.calibration.clone(),
            },
        );
        self.current_seam_gap = full.process.region.seam_gap;
        self.active_region = None;
    }

    /// `GCode.cpp:6136/6163`: resolved region config apply.
    pub(in crate::project_slice::gcode_emit) fn apply_region(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        object_index: usize,
        region_index: usize,
        region: &crate::RegionOptions,
    ) {
        let full = &traversal.resolved.views.full;
        let wipe_travel_speed = traversal
            .resolved
            .views
            .runtime_gcode
            .travel_speed
            .get_at(self.options.nozzle_config_index);
        self.options.apply_region(
            crate::project_slice::gcode_emit::motion::options::RegionApply {
                full,
                current: Some(region),
                wipe_travel_speed,
                nozzle: self.options.nozzle_diameter,
                calibration: traversal.calibration.clone(),
            },
        );
        self.current_seam_gap = region.seam_gap;
        self.active_region = Some((object_index, region_index));
    }

    /// `GCode.cpp:5796` resolves the retained region value at loop emission.
    pub(in crate::project_slice::gcode_emit) fn current_seam_gap_mm(&self) -> f64 {
        match self.current_seam_gap {
            crate::FloatOrPercent::Float(value) => value,
            crate::FloatOrPercent::Percent(value) => self.options.nozzle_diameter * value.0 / 100.0,
        }
    }
}
