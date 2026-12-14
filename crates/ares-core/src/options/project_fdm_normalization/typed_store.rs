use super::super::{
    Nullable, OrcaBool, OrcaFloat, OrcaInt, Percent, ProcessPrintSequence, ProcessTimelapseType,
};
use super::{FdmStore, FeatureFilamentSelector, ProjectSettings};

/// Typed slice config behind the store trait: fields are written directly, so
/// the slice route reaches the shared branches with no token conversion. The
/// legacy extruder has no typed field and arrives pre-read from the raw map;
/// the mixed-filament verdict is computed by the caller from the same map.
pub(super) struct TypedStore<'a> {
    settings: &'a mut ProjectSettings,
    extruder: Option<i32>,
    has_mixed_filament: bool,
}

impl<'a> TypedStore<'a> {
    pub(super) fn new(
        settings: &'a mut ProjectSettings,
        extruder: Option<i32>,
        has_mixed_filament: bool,
    ) -> Self {
        Self {
            settings,
            extruder,
            has_mixed_filament,
        }
    }

    fn selector(&self, selector: FeatureFilamentSelector) -> OrcaInt {
        let region = &self.settings.process.region;
        match selector {
            FeatureFilamentSelector::SparseInfill => region.sparse_infill_filament_id,
            FeatureFilamentSelector::OuterWall => region.outer_wall_filament_id,
            FeatureFilamentSelector::InnerWall => region.inner_wall_filament_id,
            FeatureFilamentSelector::InternalSolid => region.internal_solid_filament_id,
            FeatureFilamentSelector::TopSurface => region.top_surface_filament_id,
            FeatureFilamentSelector::BottomSurface => region.bottom_surface_filament_id,
        }
    }

    fn selector_mut(&mut self, selector: FeatureFilamentSelector) -> &mut OrcaInt {
        let region = &mut self.settings.process.region;
        match selector {
            FeatureFilamentSelector::SparseInfill => &mut region.sparse_infill_filament_id,
            FeatureFilamentSelector::OuterWall => &mut region.outer_wall_filament_id,
            FeatureFilamentSelector::InnerWall => &mut region.inner_wall_filament_id,
            FeatureFilamentSelector::InternalSolid => &mut region.internal_solid_filament_id,
            FeatureFilamentSelector::TopSurface => &mut region.top_surface_filament_id,
            FeatureFilamentSelector::BottomSurface => &mut region.bottom_surface_filament_id,
        }
    }
}

impl FdmStore for TypedStore<'_> {
    fn take_legacy_extruder(&mut self) -> Option<i32> {
        self.extruder.take()
    }

    fn selector_is_default(&self, selector: FeatureFilamentSelector) -> bool {
        self.selector(selector).0 == 0
    }

    fn set_selector(&mut self, selector: FeatureFilamentSelector, extruder: i32) {
        *self.selector_mut(selector) = OrcaInt(extruder);
    }

    fn spiral_mode(&self) -> bool {
        self.settings.process.print.spiral_mode.0
    }

    fn clear_retract_when_changing_layer(&mut self) {
        self.settings
            .project
            .print
            .retract_when_changing_layer
            .0
            .fill(OrcaBool(false));
    }

    fn clear_filament_retract_when_changing_layer(&mut self) {
        self.settings
            .filament
            .retract_overrides
            .filament_retract_when_changing_layer
            .fill(Nullable::Value(OrcaBool(false)));
    }

    fn set_wall_loops(&mut self, loops: i32) {
        self.settings.process.region.wall_loops = OrcaInt(loops);
    }

    fn set_alternate_extra_wall(&mut self, value: bool) {
        self.settings.process.region.alternate_extra_wall = OrcaBool(value);
    }

    fn set_top_shell_layers(&mut self, layers: i32) {
        self.settings.process.region.top_shell_layers = OrcaInt(layers);
    }

    fn set_sparse_infill_density(&mut self, percent: f64) {
        self.settings.process.region.sparse_infill_density = Percent(percent);
    }

    fn resolution(&self) -> Option<f64> {
        Some(self.settings.process.print.resolution.0)
    }

    fn set_resolution(&mut self, value: f64) {
        self.settings.process.print.resolution = OrcaFloat(value);
    }

    fn enable_prime_tower(&self) -> bool {
        self.settings.process.print.enable_prime_tower.0
    }

    fn set_enable_prime_tower(&mut self, value: bool) {
        self.settings.process.print.enable_prime_tower = OrcaBool(value);
    }

    fn independent_support_layer_height(&self) -> bool {
        self.settings
            .process
            .print
            .independent_support_layer_height
            .0
    }

    fn set_independent_support_layer_height(&mut self, value: bool) {
        self.settings.process.print.independent_support_layer_height = OrcaBool(value);
    }

    fn timelapse_is_smooth(&self) -> bool {
        self.settings.process.print.timelapse_type == ProcessTimelapseType::Smooth
    }

    fn wrapping_detection_enabled(&self) -> bool {
        self.settings.process.gcode.enable_wrapping_detection.0
    }

    fn print_sequence_is_by_object(&self) -> bool {
        self.settings.process.print.print_sequence == ProcessPrintSequence::ByObject
    }

    fn has_mixed_filament(&self) -> bool {
        self.has_mixed_filament
    }
}
