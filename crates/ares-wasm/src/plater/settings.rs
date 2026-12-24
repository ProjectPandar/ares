use ares_core::ArrangeSettings;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::js_error;

/// `GLCanvas3D::ArrangeSettings` as the web passes it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SettingsJson {
    distance: f32,
    enable_rotation: bool,
    allow_multi_materials_on_same_plate: bool,
    avoid_extrusion_cali_region: bool,
    align_to_y_axis: bool,
}

impl SettingsJson {
    pub(crate) fn parse(json: &str) -> Result<ArrangeSettings, JsValue> {
        let settings: Self = serde_json::from_str(json).map_err(js_error)?;
        Ok(ArrangeSettings {
            distance: settings.distance,
            enable_rotation: settings.enable_rotation,
            allow_multi_materials_on_same_plate: settings.allow_multi_materials_on_same_plate,
            avoid_extrusion_cali_region: settings.avoid_extrusion_cali_region,
            align_to_y_axis: settings.align_to_y_axis,
        })
    }

    pub(crate) fn json(settings: ArrangeSettings) -> String {
        serde_json::to_string(&Self {
            distance: settings.distance,
            enable_rotation: settings.enable_rotation,
            allow_multi_materials_on_same_plate: settings.allow_multi_materials_on_same_plate,
            avoid_extrusion_cali_region: settings.avoid_extrusion_cali_region,
            align_to_y_axis: settings.align_to_y_axis,
        })
        .expect("arrange settings serialize")
    }
}
