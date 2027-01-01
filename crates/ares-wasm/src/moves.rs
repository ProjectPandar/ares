use crate::MoveBuffers;
use ares_core::gcode_processor::{
    ChunkedMoves, FilamentChangeStatsSet, GCodeCheckResult, GCodeSettingsIds, PathConflict,
    PrintEstimatedStatistics,
};
use ares_vgcode::{
    CustomGCodeOverviewRow, FilamentLegend, MovesSlider, OptionType, SequentialView, ViewerImpl,
};
use wasm_bindgen::prelude::*;

/// Owned result of one core processed slice. Take methods empty their buffers.
#[wasm_bindgen]
pub struct SliceOutput {
    gcode: Vec<u8>,
    warnings: String,
    moves: ChunkedMoves,
    pub(crate) vertices: VertexBuffers,
    print_statistics: Option<PrintEstimatedStatistics>,
    path_conflict: Option<PathConflict>,
    gcode_check_result: GCodeCheckResult,
    prime_tower_outside: bool,
    estimation: crate::estimation::Estimation,
    pub(crate) custom_gcode_overview: Vec<CustomGCodeOverviewRow>,
    filament_map: Vec<i32>,
    filament_change_stats: FilamentChangeStatsSet,
    settings_ids: GCodeSettingsIds,
    bed_type: String,
    belt_tilt_angle: f32,
    only_gcode: bool,
}

mod processed;
mod ranges;

impl SliceOutput {
    /// `GCodeProcessorResult::print_statistics` as UTF-8 JSON bytes
    /// (`PrintEstimatedStatistics`, `GCodeProcessor.hpp:46-78`).
    pub fn take_print_statistics(&mut self) -> Vec<u8> {
        self.print_statistics.take().map_or_else(Vec::new, |stats| {
            serde_json::to_vec(&stats).expect("PrintEstimatedStatistics serializes")
        })
    }
}

#[wasm_bindgen]
impl SliceOutput {
    #[wasm_bindgen(js_name = takeGcode)]
    pub fn take_gcode(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.gcode)
    }

    #[wasm_bindgen(js_name = takeMoves)]
    pub fn take_moves(&mut self) -> MoveBuffers {
        MoveBuffers::from_chunks(std::mem::take(&mut self.moves))
    }

    #[wasm_bindgen(js_name = takeVertices)]
    pub fn take_vertices(&mut self) -> VertexBuffers {
        std::mem::take(&mut self.vertices)
    }

    /// Non-fatal path conflict as JSON, when the completed slice found one.
    #[wasm_bindgen(getter, js_name = pathConflict)]
    pub fn path_conflict(&self) -> Option<String> {
        self.path_conflict
            .as_ref()
            .map(|conflict| serde_json::to_string(conflict).expect("PathConflict serializes"))
    }

    /// `GCodeProcessorResult::gcode_check_result` as JSON (`{errorCode, printAreaErrorInfos,
    /// printHeightErrorInfos}`; `GCodeProcessor.hpp:176-185`).
    #[wasm_bindgen(getter, js_name = gcodeCheckResult)]
    pub fn gcode_check_result(&self) -> String {
        serde_json::to_string(&self.gcode_check_result).expect("GCodeCheckResult serializes")
    }

    /// `PrimeTowerOutside`'s real generated-tower footprint check.
    #[wasm_bindgen(getter, js_name = primeTowerOutside)]
    pub fn prime_tower_outside(&self) -> bool {
        self.prime_tower_outside
    }

    /// `Print::get_filament_maps()` of the finished slice: 1-based nozzle per filament.
    #[wasm_bindgen(getter, js_name = filamentMap)]
    pub fn filament_map(&self) -> Vec<i32> {
        self.filament_map.clone()
    }

    /// `Print::statistics_by_extruder()` as JSON.
    #[wasm_bindgen(getter, js_name = filamentChangeStats)]
    pub fn filament_change_stats(&self) -> String {
        serde_json::to_string(&self.filament_change_stats)
            .expect("FilamentChangeStatsSet serializes")
    }
    /// `GCodeProcessorResult::settings_ids` as JSON.
    #[wasm_bindgen(getter, js_name = settingsIds)]
    pub fn settings_ids(&self) -> String {
        serde_json::to_string(&self.settings_ids).expect("GCodeSettingsIds serializes")
    }

    /// `GCodeProcessorResult::bed_type` (`GCodeProcessor.hpp:426`).
    #[wasm_bindgen(getter, js_name = bedType)]
    pub fn bed_type(&self) -> String {
        self.bed_type.clone()
    }

    /// `GCodeProcessorResult::belt_tilt_angle` (`GCodeProcessor.hpp:369-371`).
    #[wasm_bindgen(getter, js_name = beltTiltAngle)]
    pub fn belt_tilt_angle(&self) -> f32 {
        self.belt_tilt_angle
    }

    /// True when the preview was opened from a `.gcode` file (`Plater::m_only_gcode`).
    #[wasm_bindgen(getter, js_name = onlyGcode)]
    pub fn only_gcode(&self) -> bool {
        self.only_gcode
    }

    pub fn with_only_gcode(mut self) -> Self {
        self.only_gcode = true;
        self
    }

    /// Core slicing and validation warnings as JSON.
    #[wasm_bindgen(getter, js_name = warnings)]
    pub fn warnings(&self) -> String {
        self.warnings.clone()
    }

    /// Legend estimation footer inputs as JSON (`GCodeViewer.cpp:4547-4644`).
    #[wasm_bindgen(getter)]
    pub fn estimation(&self) -> String {
        serde_json::to_string(&self.estimation).expect("Estimation serializes")
    }
}

/// Converted libvgcode vertices and palettes; no G-code parsing in the adapter.
/// Keeps the vertices loaded in libvgcode `ViewerImpl` for `viewRange` and
/// the moves slider.
#[wasm_bindgen]
#[derive(Default)]
pub struct VertexBuffers {
    count: usize,
    spiral_vase_mode: bool,
    pub(crate) viewer: ViewerImpl,
    moves_slider: MovesSlider,
    pub(crate) sequential_view: SequentialView,
    move_type_counts: Vec<u32>,
    tool_colors: Vec<u8>,
    tool_colors_rgba: Vec<u8>,
    color_print_colors: Vec<u8>,
    color_print_colors_rgba: Vec<u8>,
    layer_zs: Vec<f32>,
    layer_times: Vec<f32>,
    pub(crate) filament_legend: FilamentLegend,
    center_of_mass: Option<crate::CenterOfMassBuffers>,
}

impl VertexBuffers {
    fn from_viewer(
        mut viewer: ViewerImpl,
        spiral_vase_mode: bool,
        result: &ares_core::GCodeProcessorResult,
    ) -> Self {
        let tool_colors: Vec<u8> = viewer
            .get_tool_colors()
            .iter()
            .flat_map(|c| [c[0], c[1], c[2]])
            .collect();
        let tool_colors_rgba: Vec<u8> = viewer.get_tool_colors().iter().flat_map(|c| *c).collect();
        let color_print_colors: Vec<u8> = viewer
            .get_color_print_colors()
            .iter()
            .flat_map(|c| [c[0], c[1], c[2]])
            .collect();
        let color_print_colors_rgba: Vec<u8> = viewer
            .get_color_print_colors()
            .iter()
            .flat_map(|c| *c)
            .collect();
        // GCodeViewer::load_as_gcode (GCodeViewer.cpp:1128-1131) with the
        // `seq_top_layer_only` default "1" (AppConfig.cpp:202-203).
        viewer.toggle_top_layer_only_view_range();
        Self {
            count: viewer.vertices().len(),
            spiral_vase_mode,
            tool_colors,
            tool_colors_rgba,
            color_print_colors,
            color_print_colors_rgba,
            layer_zs: viewer.layers().get_zs(),
            layer_times: viewer.get_layers_estimated_times(),
            moves_slider: MovesSlider::new(&viewer),
            viewer,
            center_of_mass: Some(crate::CenterOfMassBuffers::from_result(result)),
            ..Self::default()
        }
    }

    fn moves_thumbs(&self) -> [u32; 2] {
        [self.moves_slider.lower, self.moves_slider.higher].map(|stop| stop as u32)
    }

    fn visible_range(&self) -> Vec<u32> {
        let [first, last] = self.viewer.get_view_visible_range();
        [first, last, self.viewer.get_current_vertex_id()]
            .map(|id| id as u32)
            .to_vec()
    }

    /// Shows the extrusion roles with bit `i` of `visible_roles` set
    /// (`EGCodeExtrusionRole` order) and the options with bit `i` of
    /// `visible_options` set (`EOptionType` order), as GCodeViewer toggles the legend.
    pub(crate) fn set_visibility(&mut self, visible_roles: u32, visible_options: u16) {
        let roles = std::array::from_fn(|i| (visible_roles >> i) & 1 == 1);
        let options = std::array::from_fn(|i| (visible_options >> i) & 1 == 1);
        self.viewer.set_visibility(roles, options);
    }
}

#[wasm_bindgen]
impl VertexBuffers {
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.count
    }
    #[wasm_bindgen(getter, js_name = spiralVaseMode)]
    pub fn spiral_vase_mode(&self) -> bool {
        self.spiral_vase_mode
    }
    /// Uint32Array: processed moves by `EMoveType`, internal split moves excluded
    /// (GCodeViewer `m_move_type_counts`).
    #[wasm_bindgen(js_name = takeMoveTypeCounts)]
    pub fn take_move_type_counts(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.move_type_counts)
    }
    /// Bit `i` set when `EOptionType` `i` is visible in the loaded
    /// `ViewerImpl` (`Settings::options_visibility`).
    #[wasm_bindgen(getter, js_name = visibleOptions)]
    pub fn visible_options(&self) -> u16 {
        OptionType::ALL
            .into_iter()
            .filter(|&option| self.viewer.is_option_visible(option))
            .fold(0, |mask, option| mask | 1 << option.index())
    }
    /// Uint8Array RGB triples.
    #[wasm_bindgen(js_name = takeToolColors)]
    pub fn take_tool_colors(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.tool_colors)
    }
    /// Uint8Array RGBA quadruples.
    #[wasm_bindgen(js_name = takeToolColorsRgba)]
    pub fn take_tool_colors_rgba(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.tool_colors_rgba)
    }
    /// Uint8Array RGB triples.
    #[wasm_bindgen(js_name = takeColorPrintColors)]
    pub fn take_color_print_colors(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.color_print_colors)
    }
    /// Uint8Array RGBA quadruples.
    #[wasm_bindgen(js_name = takeColorPrintColorsRgba)]
    pub fn take_color_print_colors_rgba(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.color_print_colors_rgba)
    }
    /// libvgcode `ViewerImpl` view range after `set_visibility` and
    /// `set_layers_view_range(min_layer, max_layer)`, as GCodeViewer toggles the
    /// legend and moves the layer slider. Returns the visible range and the
    /// current vertex: `[first, last, current]`.
    #[wasm_bindgen(js_name = viewRange)]
    pub fn view_range(
        &mut self,
        min_layer: u32,
        max_layer: u32,
        visible_roles: u32,
        visible_options: u16,
    ) -> Vec<u32> {
        self.set_visibility(visible_roles, visible_options);
        self.viewer
            .set_layers_view_range(min_layer as usize, max_layer as usize);
        self.visible_range()
    }
    /// The visibility as `viewRange` sets it, then `MovesSlider::set_layers_z_range`
    /// (GCodeViewer `set_layers_z_range` / `update_moves_slider`). Returns
    /// `[lower, higher, count]`; `sliderGcodeIdsRange` transfers the stop IDs.
    #[wasm_bindgen(js_name = movesSlider)]
    pub fn moves_slider(
        &mut self,
        min_layer: u32,
        max_layer: u32,
        visible_roles: u32,
        visible_options: u16,
    ) -> Vec<u32> {
        self.set_visibility(visible_roles, visible_options);
        self.moves_slider
            .set_layers_z_range(&mut self.viewer, [min_layer as usize, max_layer as usize]);
        let [lower, higher] = self.moves_thumbs();
        vec![
            lower,
            higher,
            self.moves_slider.alternate_values.len() as u32,
        ]
    }
    /// `MovesSlider::set_higher_value` (`IMSlider::SetHigherValue`). Returns
    /// the thumbs `[lower, higher]`.
    #[wasm_bindgen(js_name = setMovesHigher)]
    pub fn set_moves_higher(&mut self, value: i32) -> Vec<u32> {
        self.moves_slider.set_higher_value(value as isize);
        self.moves_thumbs().to_vec()
    }
    /// libvgcode `ViewerImpl::set_view_visible_range` between the moves slider
    /// thumbs (`GLCanvas3D.cpp:8263-8266`). Returns `[first, last, current]`
    /// as `viewRange`; fails before `movesSlider` has stops.
    #[wasm_bindgen(js_name = setMovesRange)]
    pub fn set_moves_range(&mut self) -> Result<Vec<u32>, JsError> {
        let Some([min, max]) = self.moves_slider.vertex_range() else {
            return Err(JsError::new("moves slider without stops"));
        };
        self.viewer.set_view_visible_range(min, max);
        Ok(self.visible_range())
    }
    /// `SequentialView::update` after `setMovesRange` and `prepareVertexColors`:
    /// `[vertex, windowVertex]` of the shown tool marker, empty while hidden.
    #[wasm_bindgen(js_name = toolMarker)]
    pub fn tool_marker(&mut self) -> Vec<u32> {
        self.sequential_view
            .update(&self.viewer)
            .map_or_else(Vec::new, |marker| {
                vec![marker.vertex as u32, marker.window_vertex as u32]
            })
    }
    /// Float32Array `[elapsedSeconds, vertexSeconds]` for the position window.
    #[wasm_bindgen(js_name = markerTime)]
    pub fn marker_time(&self, window_vertex: u32) -> Result<Vec<f32>, JsError> {
        let id = window_vertex as usize;
        if id >= self.viewer.vertices().len() {
            return Err(JsError::new("marker vertex outside loaded toolpaths"));
        }
        let time = self.viewer.get_marker_time(id);
        Ok(vec![time.elapsed_seconds, time.vertex_seconds])
    }

    /// Float32Array: libvgcode `Layers::get_zs`, one z per layer.
    #[wasm_bindgen(js_name = takeLayerZs)]
    pub fn take_layer_zs(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.layer_zs)
    }
    /// Float32Array: libvgcode `ViewerImpl::get_layers_estimated_times`, one
    /// estimated time per layer in the current time mode.
    #[wasm_bindgen(js_name = takeLayerTimes)]
    pub fn take_layer_times(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.layer_times)
    }

    /// Center-of-mass records as typed arrays (`CenterOfMassBuffers`).
    #[wasm_bindgen(js_name = takeCenterOfMass)]
    pub fn take_center_of_mass(&mut self) -> crate::CenterOfMassBuffers {
        self.center_of_mass.take().unwrap_or_default()
    }
}

/// libvgcode `EOptionType` names in index order: the bits of `viewRange`
/// `visible_options` and the values of `VertexBuffers::optionsRange`.
#[wasm_bindgen(js_name = optionTypes)]
pub fn option_types() -> Vec<String> {
    OptionType::ALL
        .iter()
        .map(|option| format!("{option:?}"))
        .collect()
}
