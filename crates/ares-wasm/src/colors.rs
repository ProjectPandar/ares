use crate::VertexBuffers;
use ares_vgcode::{
    Color, ColorRangeType, DEFAULT_EXTRUSION_ROLES_COLORS, DEFAULT_OPTIONS_COLORS, ViewType,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// All 17 libvgcode `EViewType` variants in index order (`Types.hpp:78-100`).
const VIEW_TYPES: [ViewType; ViewType::COUNT] = ViewType::ALL;

fn view_type(name: &str) -> Result<ViewType, JsError> {
    VIEW_TYPES
        .into_iter()
        .find(|view_type| format!("{view_type:?}") == name)
        .ok_or_else(|| JsError::new(&format!("unknown view type {name}")))
}

/// libvgcode `ColorRange` state (`ColorRange.hpp`). The floats are widened to
/// f64 so JSON carries the exact f32 values the legend prints.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ColorRangeView {
    range_type: &'static str,
    range: [f64; 2],
    values: Vec<f64>,
    palette: Vec<Color>,
}

#[wasm_bindgen]
impl VertexBuffers {
    /// Prepare the retained `ViewerImpl::update_colors` cache once after setting
    /// visibility and view type. Range reads apply `update_colors_texture` graying.
    #[wasm_bindgen(js_name = prepareVertexColors)]
    pub fn prepare_vertex_colors(
        &mut self,
        view_type_name: &str,
        visible_roles: u32,
        visible_options: u16,
    ) -> Result<(), JsError> {
        let view_type = view_type(view_type_name)?;
        self.set_visibility(visible_roles, visible_options);
        if self.viewer.get_view_type() != view_type {
            self.viewer.set_view_type(view_type);
        }
        self.viewer.colors();
        Ok(())
    }

    #[wasm_bindgen(js_name = vertexColorsRange)]
    pub fn vertex_colors_range(&mut self, first: u32, count: u32) -> Result<Vec<u8>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self.viewer.texture_colors_range(range).into_flattened())
    }

    /// Uint8Array RGBA stride4 matching `vertexColorsRange` with per-vertex alpha.
    #[wasm_bindgen(js_name = vertexColorsRgbaRange)]
    pub fn vertex_colors_rgba_range(&mut self, first: u32, count: u32) -> Result<Vec<u8>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self
            .viewer
            .texture_colors_rgba_range(range)
            .into_flattened())
    }

    /// `ViewerImpl::is_translucent_filaments` (`ViewerImpl.hpp:127`).
    #[wasm_bindgen(getter, js_name = isTranslucentFilaments)]
    pub fn is_translucent_filaments(&self) -> bool {
        self.viewer.is_translucent_filaments()
    }

    /// `ViewerImpl::set_translucent_filaments` (`ViewerImpl.cpp:1594-1600`).
    #[wasm_bindgen(js_name = setTranslucentFilaments)]
    pub fn set_translucent_filaments(&mut self, value: bool) {
        self.viewer.set_translucent_filaments(value);
    }

    /// Trailing translucent entry count in `enabledSegmentsRange` (`ViewerImpl.cpp:1357-1368`).
    #[wasm_bindgen(js_name = enabledTranslucentSegmentsCount)]
    pub fn enabled_translucent_segments_count(&mut self) -> u32 {
        self.viewer.enabled_translucent_segments_count() as u32
    }

    /// `ViewerImpl::has_translucent_toolpaths` (`ViewerImpl.hpp:81`).
    #[wasm_bindgen(js_name = hasTranslucentToolpaths)]
    pub fn has_translucent_toolpaths(&mut self) -> bool {
        self.viewer.has_translucent_toolpaths()
    }

    /// Whether `vertexColorsRange` currently grays out vertices below the top layer.
    #[wasm_bindgen(js_name = colorsTopLayerOnly)]
    pub fn colors_top_layer_only(&self) -> bool {
        self.viewer.colors_top_layer_only()
    }

    /// JSON `{rangeType, range, values, palette}` of libvgcode
    /// `ViewerImpl::get_color_range(view_type)` after `prepareVertexColors`, or `null`
    /// for a view type without a range or with an unset range.
    #[wasm_bindgen(js_name = colorRange)]
    pub fn color_range(&self, view_type_name: &str) -> Result<String, JsError> {
        let range = self
            .viewer
            .get_color_range(view_type(view_type_name)?)
            .filter(|range| {
                let [min, max] = range.get_range();
                min.is_finite() && max.is_finite() && min <= max
            })
            .map(|range| ColorRangeView {
                range_type: match range.get_type() {
                    ColorRangeType::Linear => "Linear",
                    ColorRangeType::Logarithmic => "Logarithmic",
                },
                range: range.get_range().map(f64::from),
                values: range.get_values().into_iter().map(f64::from).collect(),
                palette: range.get_palette().to_vec(),
            });
        Ok(serde_json::to_string(&range).expect("color range serializes"))
    }
}

/// libvgcode `EViewType` names `prepareVertexColors` and `colorRange` accept, in index order.
#[wasm_bindgen(js_name = viewTypes)]
pub fn view_types() -> Vec<String> {
    VIEW_TYPES
        .iter()
        .map(|view_type| format!("{view_type:?}"))
        .collect()
}

/// Uint8Array RGB triples: libvgcode `DEFAULT_EXTRUSION_ROLES_COLORS` in `EGCodeExtrusionRole` order.
#[wasm_bindgen(js_name = roleColors)]
pub fn role_colors() -> Vec<u8> {
    DEFAULT_EXTRUSION_ROLES_COLORS.as_flattened().to_vec()
}

/// Uint8Array RGB triples: libvgcode `DEFAULT_OPTIONS_COLORS` in `EOptionType` order.
#[wasm_bindgen(js_name = optionColors)]
pub fn option_colors() -> Vec<u8> {
    DEFAULT_OPTIONS_COLORS.as_flattened().to_vec()
}
