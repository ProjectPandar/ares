use crate::VertexBuffers;
use ares_vgcode::TimeMode;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LayerColorsStateView {
    lit_layers: [i32; 2],
    grey_below_layer: i32,
    dim_brightness: f64,
    kept_vertex: i32,
}

fn time_mode_name(mode: TimeMode) -> &'static str {
    match mode {
        TimeMode::Normal => "Normal",
        TimeMode::Stealth => "Stealth",
    }
}

fn parse_time_mode(name: &str) -> Result<TimeMode, JsValue> {
    match name {
        "Normal" => Ok(TimeMode::Normal),
        "Stealth" => Ok(TimeMode::Stealth),
        _ => {
            #[cfg(target_arch = "wasm32")]
            {
                Err(JsValue::from_str(&format!("unknown time mode {name}")))
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                Err(JsValue::UNDEFINED)
            }
        }
    }
}

#[wasm_bindgen]
impl VertexBuffers {
    /// `ViewerImpl::is_dim_previous_layers` (`ViewerImpl.hpp:121`).
    #[wasm_bindgen(getter, js_name = isDimPreviousLayers)]
    pub fn is_dim_previous_layers(&self) -> bool {
        self.viewer.is_dim_previous_layers()
    }

    /// `ViewerImpl::set_dim_previous_layers` (`ViewerImpl.cpp:1586-1592`).
    #[wasm_bindgen(js_name = setDimPreviousLayers)]
    pub fn set_dim_previous_layers(&mut self, value: bool) {
        self.viewer.set_dim_previous_layers(value);
    }

    /// `ViewerImpl::get_dim_previous_layers_brightness` (`ViewerImpl.hpp:123`).
    #[wasm_bindgen(getter, js_name = dimPreviousLayersBrightness)]
    pub fn dim_previous_layers_brightness(&self) -> f32 {
        self.viewer.get_dim_previous_layers_brightness()
    }

    /// `ViewerImpl::set_dim_previous_layers_brightness` (`ViewerImpl.cpp:1602-1607`).
    #[wasm_bindgen(js_name = setDimPreviousLayersBrightness)]
    pub fn set_dim_previous_layers_brightness(&mut self, value: f32) {
        self.viewer.set_dim_previous_layers_brightness(value);
    }

    /// JSON `{litLayers, greyBelowLayer, dimBrightness, keptVertex}` matching
    /// `ViewerImpl::set_layer_colors` (`ViewerImpl.cpp:1429-1456`).
    #[wasm_bindgen(js_name = layerColorsState)]
    pub fn layer_colors_state(&self) -> String {
        let state = self.viewer.layer_colors_state();
        let view = LayerColorsStateView {
            lit_layers: state.lit_layers,
            grey_below_layer: state.grey_below_layer,
            dim_brightness: f64::from(state.dim_brightness),
            kept_vertex: state.kept_vertex,
        };
        serde_json::to_string(&view).expect("layer colors state serializes")
    }

    /// `ViewerImpl::get_time_mode` (`ViewerImpl.hpp:107`): `"Normal"` or `"Stealth"`.
    #[wasm_bindgen(getter, js_name = timeMode)]
    pub fn time_mode(&self) -> String {
        time_mode_name(self.viewer.get_time_mode()).to_owned()
    }

    /// `ViewerImpl::set_time_mode` (`ViewerImpl.cpp:1556-1564`).
    #[wasm_bindgen(js_name = setTimeMode)]
    pub fn set_time_mode(&mut self, mode: &str) -> Result<(), JsValue> {
        self.viewer.set_time_mode(parse_time_mode(mode)?);
        Ok(())
    }

    /// `ViewerImpl::get_time_modes` (`ViewerImpl.cpp:1609-1618`).
    #[wasm_bindgen(js_name = timeModes)]
    pub fn time_modes(&self) -> Vec<String> {
        self.viewer
            .get_time_modes()
            .into_iter()
            .map(|mode| time_mode_name(mode).to_owned())
            .collect()
    }
}
