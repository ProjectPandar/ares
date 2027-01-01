use super::{SliceOutput, VertexBuffers};
use ares_core::ProcessedGCode;
use ares_vgcode::{ViewerImpl, convert::ProcessorConversion, filament_legend};

impl SliceOutput {
    /// Tool colors are the result's `extruder_colors`: the `filament_colour`
    /// GUI_Preview passes (`GUI_Preview.cpp:680`, `Plater.cpp:16889-16901`).
    pub fn from_processed(output: ProcessedGCode) -> Self {
        let result = &output.result;
        let mut conversion = ProcessorConversion::new(result);
        for chunk in result.moves.chunks() {
            conversion.extend(chunk);
        }
        let (data, counts) = conversion.finish_with_counts();
        let move_type_counts = counts.to_vec();
        let spiral_vase_mode = data.spiral_vase_mode;
        let mut viewer = ViewerImpl::default();
        viewer.load(data);
        let filament_legend = filament_legend(&viewer, result);
        let estimation = crate::estimation::Estimation::from(&output);
        let mut vertices = VertexBuffers::from_viewer(viewer, spiral_vase_mode, result);
        vertices.move_type_counts = move_type_counts;
        vertices.filament_legend = filament_legend;
        let warnings = crate::warnings::json(&output.warnings, &output.validation_warnings);
        Self {
            gcode: output.gcode,
            warnings,
            moves: output.result.moves,
            vertices,
            print_statistics: Some(output.result.print_statistics),
            path_conflict: output.result.path_conflict,
            gcode_check_result: output.result.gcode_check_result,
            prime_tower_outside: output.prime_tower_outside,
            estimation,
            custom_gcode_overview: Vec::new(),
            filament_map: output.result.filament_map.clone(),
            filament_change_stats: output.result.filament_change_stats,
            settings_ids: output.result.settings_ids.clone(),
            bed_type: output.result.bed_type.as_str().to_owned(),
            belt_tilt_angle: output.result.belt_tilt_angle,
            only_gcode: false,
        }
    }
}
