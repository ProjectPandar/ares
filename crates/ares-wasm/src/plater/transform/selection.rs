//! One selection-transform binding for move, rotate and scale of any selection
//! (`Selection::translate` / `rotate` / `scale_and_translate`; `GLCanvas3D::do_move` /
//! `do_rotate` / `do_scale`). `keys` are flat `(object, part, instance)` triples in the
//! original volume order.

use ares_core::plater::{SelectionKey, SelectionMode, SelectionOperation};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::coordinates::coordinate_type;
use super::{PlaterSession, js_error};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeometryJson {
    center: [f64; 3],
    size: [f64; 3],
    sphere_center: [f64; 3],
    sphere_radius: f64,
    axes: [[f64; 3]; 3],
    move_axes: Vec<[[f64; 3]; 3]>,
}

fn world() -> String {
    "world".to_owned()
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum OperationJson {
    Translate {
        displacement: [f64; 3],
        #[serde(default = "world")]
        coordinates: String,
    },
    Rotate {
        radians: [f64; 3],
    },
    Scale {
        factor: [f64; 3],
        #[serde(default = "world")]
        coordinates: String,
        #[serde(default)]
        absolute: bool,
    },
}

fn selection_mode(value: &str) -> Result<SelectionMode, JsValue> {
    match value {
        "instance" => Ok(SelectionMode::Instance),
        "volume" => Ok(SelectionMode::Volume),
        other => Err(js_error(format!("unknown selection mode {other}"))),
    }
}

fn selection_keys(values: &[u32]) -> Result<Vec<SelectionKey>, JsValue> {
    if !values.len().is_multiple_of(3) {
        return Err(js_error(format!(
            "expected flat (object, part, instance) triples, got {} values",
            values.len()
        )));
    }
    Ok(values
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[object, volume, instance]| SelectionKey {
            object: object as usize,
            volume: volume as usize,
            instance: instance as usize,
        })
        .collect())
}

impl OperationJson {
    fn into_operation(self) -> Result<SelectionOperation, JsValue> {
        Ok(match self {
            Self::Translate {
                displacement,
                coordinates,
            } => SelectionOperation::Translate {
                displacement,
                coordinates: coordinate_type(&coordinates)?,
            },
            Self::Rotate { radians } => SelectionOperation::Rotate { radians },
            Self::Scale {
                factor,
                coordinates,
                absolute,
            } => SelectionOperation::Scale {
                factor,
                coordinates: coordinate_type(&coordinates)?,
                absolute,
            },
        })
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// Moves, rotates or scales the selected volumes (`mode` `"instance"` or `"volume"`, `keys`
    /// flat `(object, part, instance)` triples, `operation` JSON such as
    /// `{"kind":"translate","displacement":[10,5,0],"coordinates":"world"}`,
    /// `{"kind":"rotate","radians":[0,0,0.5235987755982988]}` or
    /// `{"kind":"scale","factor":[1.5,1.5,1.5],"coordinates":"world","absolute":false}`).
    /// The world-space selection box and bounding sphere of `keys` (flat `(object, part,
    /// instance)` triples), JSON `{center, size, sphereCenter, sphereRadius}`.
    #[wasm_bindgen(js_name = selectionGeometry)]
    pub fn selection_geometry(&self, keys: Vec<u32>, coordinates: &str) -> Result<String, JsValue> {
        let geometry = self
            .session
            .selection_geometry(&selection_keys(&keys)?, coordinate_type(coordinates)?)
            .map_err(js_error)?;
        serde_json::to_string(&GeometryJson {
            center: geometry.center,
            size: geometry.size,
            sphere_center: geometry.sphere_center,
            sphere_radius: geometry.sphere_radius,
            axes: geometry.axes,
            move_axes: geometry.move_axes,
        })
        .map_err(js_error)
    }

    /// "Center" of chosen parts (`Selection::center`, `Selection.cpp:543-555`).
    #[wasm_bindgen(js_name = centerParts)]
    pub fn center_parts(&mut self, keys: Vec<u32>) -> Result<(), JsValue> {
        self.session
            .center_parts(&selection_keys(&keys)?)
            .map_err(js_error)
    }

    /// "Mirror" of chosen parts along world `axis` (`GLCanvas3D::mirror_selection`, `GLCanvas3D.cpp:3216-3226`).
    #[wasm_bindgen(js_name = mirrorParts)]
    pub fn mirror_parts(&mut self, keys: Vec<u32>, axis: usize) -> Result<(), JsValue> {
        self.session
            .mirror_parts(&selection_keys(&keys)?, axis)
            .map_err(js_error)
    }

    /// Every sinking volume's white contour (`GLVolume::SinkingContours::update`, `3DScene.cpp:146-185`):
    /// an array of `{object, volume, instance, vertices}` with `vertices` a Float32Array of xyz triangles.
    #[wasm_bindgen(js_name = sinkingContours)]
    pub fn sinking_contours(&self) -> Result<js_sys::Array, JsValue> {
        let entries = self.session.sinking_contours().map_err(js_error)?;
        let array = js_sys::Array::new();
        for entry in entries {
            let object = js_sys::Object::new();
            let set = |key: &str, value: &JsValue| {
                js_sys::Reflect::set(&object, &JsValue::from_str(key), value)
            };
            let fail = |value: JsValue| js_error(format!("{value:?}"));
            set("object", &JsValue::from_f64(entry.object as f64)).map_err(fail)?;
            set("volume", &JsValue::from_f64(entry.volume as f64)).map_err(fail)?;
            set("instance", &JsValue::from_f64(entry.instance as f64)).map_err(fail)?;
            set(
                "vertices",
                &js_sys::Float32Array::from(entry.vertices.as_slice()).into(),
            )
            .map_err(fail)?;
            array.push(&object.into());
        }
        Ok(array)
    }

    #[wasm_bindgen(js_name = transformSelection)]
    pub fn transform_selection(
        &mut self,
        mode: &str,
        keys: Vec<u32>,
        operation: &str,
    ) -> Result<(), JsValue> {
        let operation: OperationJson = serde_json::from_str(operation).map_err(js_error)?;
        self.session
            .transform_selection(
                selection_mode(mode)?,
                &selection_keys(&keys)?,
                operation.into_operation()?,
            )
            .map_err(js_error)
    }
}
