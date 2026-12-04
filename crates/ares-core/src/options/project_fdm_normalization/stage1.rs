use super::super::{Nullable, OrcaBool, OrcaFloat, OrcaInt, Percent};
use super::{
    ProjectSettings, SPIRAL_ALTERNATE_EXTRA_WALL, SPIRAL_RETRACT, SPIRAL_SPARSE_INFILL_DENSITY,
    SPIRAL_TOP_SHELL_LAYERS, SPIRAL_WALL_LOOPS, legacy_extruder_assignments, normalized_resolution,
};

pub(crate) fn normalize_imported_extruder(settings: &mut ProjectSettings, extruder: Option<i32>) {
    let region = &mut settings.process.region;
    let selectors = [
        &mut region.sparse_infill_filament_id,
        &mut region.outer_wall_filament_id,
        &mut region.inner_wall_filament_id,
        &mut region.internal_solid_filament_id,
        &mut region.top_surface_filament_id,
        &mut region.bottom_surface_filament_id,
    ];
    let assignments =
        legacy_extruder_assignments(extruder, selectors.each_ref().map(|id| Some(id.0)));
    for (selector, assignment) in selectors.into_iter().zip(assignments) {
        if let Some(id) = assignment {
            *selector = OrcaInt(id);
        }
    }
}

pub(super) fn normalize(settings: &mut ProjectSettings) {
    if settings.process.print.spiral_mode.0 {
        settings
            .project
            .print
            .retract_when_changing_layer
            .0
            .fill(OrcaBool(SPIRAL_RETRACT));
        settings
            .filament
            .retract_overrides
            .filament_retract_when_changing_layer
            .fill(Nullable::Value(OrcaBool(SPIRAL_RETRACT)));

        settings.process.region.wall_loops = OrcaInt(SPIRAL_WALL_LOOPS);
        settings.process.region.alternate_extra_wall = OrcaBool(SPIRAL_ALTERNATE_EXTRA_WALL);
        settings.process.region.top_shell_layers = OrcaInt(SPIRAL_TOP_SHELL_LAYERS);
        settings.process.region.sparse_infill_density = Percent(SPIRAL_SPARSE_INFILL_DENSITY);
    }

    settings.process.print.resolution =
        OrcaFloat(normalized_resolution(settings.process.print.resolution.0));
}
