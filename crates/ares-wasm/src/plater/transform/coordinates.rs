//! The coordinate-aware Position, Scale and Size bindings (`GizmoObjectManipulation.cpp:115-205,
//! 317-349, 408-498`; `Selection.cpp:1279-1341, 1627-1706`). `"world"` and `"object"` are the two
//! choices one whole copy offers (`docs/architecture/2026-12-23-plater-object-coordinates.md`).

use ares_core::{CoordinateType, PositionEdit, ScaleEdit};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

/// A Position field edit as the web passes it (`PositionEdit`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PositionEditJson {
    axis: usize,
    value: f64,
}

impl PositionEditJson {
    fn parse(json: &str) -> Result<PositionEdit, JsValue> {
        let edit: Self = serde_json::from_str(json).map_err(js_error)?;
        Ok(PositionEdit {
            axis: edit.axis,
            value: edit.value,
        })
    }
}

/// A scale or size field edit as the web passes it (`ScaleEdit`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScaleEditJson {
    axis: usize,
    value: f64,
    uniform: bool,
}

impl ScaleEditJson {
    fn parse(json: &str) -> Result<ScaleEdit, JsValue> {
        let edit: Self = serde_json::from_str(json).map_err(js_error)?;
        Ok(ScaleEdit {
            axis: edit.axis,
            value: edit.value,
            uniform: edit.uniform,
        })
    }
}

fn coordinate_type(value: &str) -> Result<CoordinateType, JsValue> {
    match value {
        "world" => Ok(CoordinateType::World),
        "object" => Ok(CoordinateType::Object),
        other => Err(js_error(format!("unknown coordinate type {other}"))),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The Position field values `[x, y, z]` in `coordinate` (`update_settings_value`).
    #[wasm_bindgen(js_name = positionFields)]
    pub fn position_fields(
        &self,
        object: usize,
        instance: usize,
        coordinate: &str,
    ) -> Result<Vec<f64>, JsValue> {
        self.session
            .instance_position(object, instance, coordinate_type(coordinate)?)
            .map(Vec::from)
            .map_err(js_error)
    }

    /// A Position field edit, `edit_json` `{axis, value}`, in `coordinate`
    /// (`change_position_value`).
    #[wasm_bindgen(js_name = setPosition)]
    pub fn set_position(
        &mut self,
        object: usize,
        instance: usize,
        edit_json: &str,
        coordinate: &str,
    ) -> Result<(), JsValue> {
        let edit = PositionEditJson::parse(edit_json)?;
        self.session
            .set_instance_position(object, instance, edit, coordinate_type(coordinate)?)
            .map_err(js_error)
    }

    /// The Scale (percent) and Size (mm) fields, `[scale x, y, z, size x, y, z]`, in `coordinate`
    /// (`GizmoObjectManipulation::update_settings_value`).
    #[wasm_bindgen(js_name = scaleAndSize)]
    pub fn scale_and_size(
        &self,
        object: usize,
        instance: usize,
        coordinate: &str,
    ) -> Result<Vec<f64>, JsValue> {
        let (scale, size) = self
            .session
            .scale_and_size(object, instance, coordinate_type(coordinate)?)
            .map_err(js_error)?;
        Ok([scale, size].concat())
    }

    /// A "Scale ratios" field edit, `edit_json` `{axis, value, uniform}`, in `coordinate`
    /// (`change_scale_value`).
    #[wasm_bindgen(js_name = setScale)]
    pub fn set_scale(
        &mut self,
        object: usize,
        instance: usize,
        edit_json: &str,
        coordinate: &str,
    ) -> Result<(), JsValue> {
        let edit = ScaleEditJson::parse(edit_json)?;
        self.session
            .set_scale(object, instance, edit, coordinate_type(coordinate)?)
            .map_err(js_error)
    }

    /// A "Size" field edit, `edit_json` `{axis, value, uniform}`, in `coordinate`
    /// (`change_size_value`).
    #[wasm_bindgen(js_name = setSize)]
    pub fn set_size(
        &mut self,
        object: usize,
        instance: usize,
        edit_json: &str,
        coordinate: &str,
    ) -> Result<(), JsValue> {
        let edit = ScaleEditJson::parse(edit_json)?;
        self.session
            .set_size(object, instance, edit, coordinate_type(coordinate)?)
            .map_err(js_error)
    }
}
