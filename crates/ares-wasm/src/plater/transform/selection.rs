//! One selection-transform binding for move, rotate and scale of any selection
//! (`Selection::translate` / `rotate` / `scale_and_translate`; `GLCanvas3D::do_move` /
//! `do_rotate` / `do_scale`). `keys` are flat `(object, part, instance)` triples in the
//! original volume order.

use ares_core::plater::{SelectionKey, SelectionMode, SelectionOperation};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::coordinates::coordinate_type;
use super::{PlaterSession, js_error};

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
