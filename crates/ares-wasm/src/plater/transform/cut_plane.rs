use ares_core::{
    CutConnector, CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType,
    CutFrame, CutGroove, CutPlaneCutLine, CutPlaneDragMove, CutPlaneDragRotate,
};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

fn cut_plane_json(state: &ares_core::CutPlaneState) -> Result<String, JsValue> {
    serde_json::to_string(state).map_err(js_error)
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = cutPlaneOpen)]
    pub fn cut_plane_open(&mut self, object: usize, instance: usize) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_open(object, instance)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneState)]
    pub fn cut_plane_state(&self) -> Option<String> {
        self.session
            .cut_plane_state()
            .and_then(|state| cut_plane_json(&state).ok())
    }

    #[wasm_bindgen(js_name = cutPlaneSetCenter)]
    pub fn cut_plane_set_center(&mut self, x: f64, y: f64, z: f64) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_set_center([x, y, z])
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneSetRotation)]
    pub fn cut_plane_set_rotation(&mut self, x: f64, y: f64, z: f64) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_set_rotation([x, y, z])
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneReset)]
    pub fn cut_plane_reset(&mut self) -> Result<String, JsValue> {
        let state = self.session.cut_plane_reset().map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneTogglePart)]
    pub fn cut_plane_toggle_part(
        &mut self,
        origin: &str,
        direction: &str,
    ) -> Result<String, JsValue> {
        let origin: [f64; 3] = serde_json::from_str(origin).map_err(js_error)?;
        let direction: [f64; 3] = serde_json::from_str(direction).map_err(js_error)?;
        let state = self
            .session
            .cut_plane_toggle_part(origin, direction)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneClose)]
    pub fn cut_plane_close(&mut self) {
        self.session.cut_plane_close();
    }

    #[wasm_bindgen(js_name = cutPlaneFlip)]
    pub fn cut_plane_flip(&mut self) -> Result<String, JsValue> {
        let state = self.session.cut_plane_flip().map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneShift)]
    pub fn cut_plane_shift(&mut self, delta: f64) -> Result<String, JsValue> {
        let state = self.session.cut_plane_shift(delta).map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneDragMove)]
    pub fn cut_plane_drag_move(&mut self, request: &str) -> Result<String, JsValue> {
        let request: CutPlaneDragMove = serde_json::from_str(request).map_err(js_error)?;
        let state = self
            .session
            .cut_plane_drag_move(request)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneDragRotate)]
    pub fn cut_plane_drag_rotate(&mut self, request: &str) -> Result<String, JsValue> {
        let request: CutPlaneDragRotate = serde_json::from_str(request).map_err(js_error)?;
        let state = self
            .session
            .cut_plane_drag_rotate(request)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneCutLine)]
    pub fn cut_plane_cut_line(&mut self, request: &str) -> Result<bool, JsValue> {
        let request: CutPlaneCutLine = serde_json::from_str(request).map_err(js_error)?;
        self.session.cut_plane_cut_line(request).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutPlaneConnectors)]
    pub fn cut_plane_connectors(&self) -> Result<String, JsValue> {
        let connectors = self.session.cut_plane_connectors().map_err(js_error)?;
        serde_json::to_string(&connectors).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorAdd)]
    pub fn cut_connector_add(&mut self, position: &str) -> Result<(), JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        let template = CutConnector {
            position,
            rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            radius: 1.25,
            height: 3.0,
            radius_tolerance: 0.0,
            height_tolerance: 0.1,
            z_angle: 0.0,
            attributes: CutConnectorAttributes {
                kind: CutConnectorType::Plug,
                style: CutConnectorStyle::Prism,
                shape: CutConnectorShape::Circle,
            },
            space_proportion: 0.3,
            bulge_proportion: 0.15,
        };
        self.session
            .cut_connector_add_with(position, template)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorMove)]
    pub fn cut_connector_move(&mut self, index: usize, position: &str) -> Result<(), JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        self.session
            .cut_connector_move(index, position)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorRemove)]
    pub fn cut_connector_remove(&mut self, index: usize) -> Result<(), JsValue> {
        self.session
            .cut_connector_remove(index)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorClear)]
    pub fn cut_connector_clear(&mut self) -> Result<(), JsValue> {
        self.session.cut_connector_clear().map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutGrooveMetrics)]
    pub fn cut_groove_metrics(&self, frame: &str, groove: &str) -> Result<String, JsValue> {
        let frame: CutFrame = serde_json::from_str(frame).map_err(js_error)?;
        let groove: CutGroove = serde_json::from_str(groove).map_err(js_error)?;
        let metrics = self
            .session
            .cut_groove_metrics(frame, groove)
            .map_err(js_error)?;
        serde_json::to_string(&metrics).map_err(js_error)
    }

    /// The halves of the open Dovetail cut: part count, per part `[upper, model part, triangles]`, then all positions.
    #[wasm_bindgen(js_name = cutGroovePreview)]
    pub fn cut_groove_preview(&self, frame: &str, groove: &str) -> Result<Vec<f32>, JsValue> {
        let frame: CutFrame = serde_json::from_str(frame).map_err(js_error)?;
        let groove: CutGroove = serde_json::from_str(groove).map_err(js_error)?;
        let parts = self
            .session
            .cut_groove_preview(frame, groove)
            .map_err(js_error)?;
        let mut out = vec![parts.len() as f32];
        for part in &parts {
            out.extend([
                f32::from(u8::from(part.upper)),
                f32::from(u8::from(part.model_part)),
                (part.positions.len() / 9) as f32,
            ]);
        }
        for part in &parts {
            out.extend_from_slice(&part.positions);
        }
        Ok(out)
    }

    #[wasm_bindgen(js_name = cutPlaneValidation)]
    pub fn cut_plane_validation(&self) -> Result<String, JsValue> {
        let validation = self.session.cut_connector_validation().map_err(js_error)?;
        serde_json::to_string(&validation).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorAddWith)]
    pub fn cut_connector_add_with(
        &mut self,
        position: &str,
        template: &str,
    ) -> Result<String, JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        let template: CutConnector = serde_json::from_str(template).map_err(js_error)?;
        let connector = self
            .session
            .cut_connector_add_with(position, template)
            .map_err(js_error)?;
        serde_json::to_string(&connector).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorsReplace)]
    pub fn cut_connectors_replace(&mut self, connectors: &str) -> Result<String, JsValue> {
        let connectors: Vec<CutConnector> = serde_json::from_str(connectors).map_err(js_error)?;
        let connectors = self
            .session
            .cut_connectors_replace(connectors)
            .map_err(js_error)?;
        serde_json::to_string(&connectors).map_err(js_error)
    }
}
