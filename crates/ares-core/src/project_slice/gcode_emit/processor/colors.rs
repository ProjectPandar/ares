use crate::options::FilamentGCodeSourceOptions;

pub(in crate::project_slice::gcode_emit) fn extruder_colors(
    filament: &FilamentGCodeSourceOptions,
) -> Vec<String> {
    // `GCodeProcessorResult::extruder_colors`: `filament_colour` padded
    // to `filaments_count`, missing/empty slots → `#FF8000`
    // (`GCodeProcessor::apply_config`, `GCodeProcessor.cpp:2321-2343`).
    (0..filament.filament_diameter.0.len())
        .map(|id| {
            filament
                .filament_colour
                .0
                .get(id)
                .filter(|value| !value.is_empty())
                .cloned()
                .unwrap_or_else(|| "#FF8000".to_string())
        })
        .collect::<Vec<_>>()
}
