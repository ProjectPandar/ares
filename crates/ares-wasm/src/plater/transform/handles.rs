//! The handle frame query for Object coordinates (`Selection.cpp:1126-1200`,
//! `Geometry.cpp:431-464, 624-628`; `docs/architecture/2026-12-24-plater-object-handles.md`).

use ares_core::InstanceFrame;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::PlaterSession;
use super::coordinates::coordinate_type;
use super::js_error;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstanceFrameJson {
    center: [f64; 3],
    pivot: [f64; 3],
    size: [f64; 3],
    axes: [[f64; 3]; 3],
    move_axes: [[f64; 3]; 3],
}

impl From<InstanceFrame> for InstanceFrameJson {
    fn from(frame: InstanceFrame) -> Self {
        Self {
            center: frame.center,
            pivot: frame.pivot,
            size: frame.size,
            axes: frame.axes,
            move_axes: frame.move_axes,
        }
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The handle frame and Object move axes of one copy in `coordinate`.
    #[wasm_bindgen(js_name = instanceFrame)]
    pub fn instance_frame(
        &self,
        object: usize,
        instance: usize,
        coordinate: &str,
    ) -> Result<String, JsValue> {
        let frame = self
            .session
            .instance_frame(object, instance, coordinate_type(coordinate)?)
            .map_err(js_error)?;
        serde_json::to_string(&InstanceFrameJson::from(frame)).map_err(js_error)
    }
}
