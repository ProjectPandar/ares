//! Whole-instance align and distribute with explicit selected copies and coordinates
//! (`GLGizmoAlignment.cpp:57-94, 276-531, 581-619`).

use wasm_bindgen::prelude::*;

use super::coordinates::coordinate_type;
use super::parts::{align_parent, align_type, distribute_type};
use super::{PlaterSession, js_error};

fn instances(json: &str) -> Result<Vec<(usize, usize)>, JsValue> {
    let pairs: Vec<[usize; 2]> = serde_json::from_str(json).map_err(js_error)?;
    Ok(pairs
        .into_iter()
        .map(|[object, instance]| (object, instance))
        .collect())
}

#[wasm_bindgen]
impl PlaterSession {
    /// Align explicit selected `(object, instance)` pairs (`instancesJson`).
    #[wasm_bindgen(js_name = alignInstances)]
    pub fn align_instances(
        &mut self,
        instances_json: &str,
        align_code: u32,
        parent_code: u32,
        coordinates: &str,
    ) -> Result<(), JsValue> {
        self.session
            .align_instances(
                &instances(instances_json)?,
                align_type(align_code)?,
                align_parent(parent_code)?,
                coordinate_type(coordinates)?,
            )
            .map_err(js_error)
    }

    /// Distribute explicit selected `(object, instance)` pairs (`instancesJson`).
    #[wasm_bindgen(js_name = distributeInstances)]
    pub fn distribute_instances(
        &mut self,
        instances_json: &str,
        distribute_code: u32,
        coordinates: &str,
    ) -> Result<(), JsValue> {
        self.session
            .distribute_instances(
                &instances(instances_json)?,
                distribute_type(distribute_code)?,
                coordinate_type(coordinates)?,
            )
            .map_err(js_error)
    }
}
