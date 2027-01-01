//! Add Primitive bindings for the plater session (`ObjectList::load_shape_object`,
//! `GUI_ObjectList.cpp:2547-2805`).

use ares_core::{PartType, PrimitiveShape, PrimitiveSizeField};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Serialize)]
struct SizeField {
    label: &'static str,
    value: f64,
}

impl From<PrimitiveSizeField> for SizeField {
    fn from(field: PrimitiveSizeField) -> Self {
        Self {
            label: field.label,
            value: field.value,
        }
    }
}

fn shape(name: &str) -> Result<PrimitiveShape, JsValue> {
    PrimitiveShape::from_name(name)
        .ok_or_else(|| js_error(format!("unknown primitive shape {name}")))
}

pub(crate) fn part_type(name: &str) -> Result<PartType, JsValue> {
    PartType::from_name(name).ok_or_else(|| js_error(format!("unknown part type {name}")))
}

#[wasm_bindgen]
impl PlaterSession {
    /// `primitive_size_fields(type_name)` as JSON `[{label, value}]`.
    #[wasm_bindgen(js_name = primitiveSizeFields)]
    pub fn primitive_size_fields(&self, type_name: &str) -> Result<String, JsValue> {
        let fields: Vec<SizeField> = self
            .session
            .primitive_size_fields(shape(type_name)?)
            .into_iter()
            .map(SizeField::from)
            .collect();
        serde_json::to_string(&fields).map_err(js_error)
    }

    /// `ObjectList::load_shape_object` + `load_mesh_object`: adds one primitive object when
    /// `selection_active` is false; returns the new object's scene index.
    #[wasm_bindgen(js_name = addPrimitive)]
    pub fn add_primitive(
        &mut self,
        type_name: &str,
        size_json: &str,
        selection_active: bool,
    ) -> Result<Option<usize>, JsValue> {
        let size: Vec<f64> = serde_json::from_str(size_json).map_err(js_error)?;
        self.session
            .add_primitive(shape(type_name)?, &size, selection_active)
            .map_err(js_error)
    }

    /// Validate the size before the web layer takes an undo snapshot.
    #[wasm_bindgen(js_name = checkPrimitiveSize)]
    pub fn check_primitive_size(&self, type_name: &str, size_json: &str) -> Result<(), JsValue> {
        let size: Vec<f64> = serde_json::from_str(size_json).map_err(js_error)?;
        self.session
            .check_primitive_size(shape(type_name)?, &size)
            .map_err(js_error)
    }

    /// `ObjectList::load_generic_subobject` (`GUI_ObjectList.cpp:2645-2753`).
    #[wasm_bindgen(js_name = addPart)]
    pub fn add_part(
        &mut self,
        object: usize,
        instance: usize,
        type_name: &str,
        request_json: &str,
    ) -> Result<usize, JsValue> {
        let request: serde_json::Value = serde_json::from_str(request_json).map_err(js_error)?;
        let size: Vec<f64> = serde_json::from_value(request["size"].clone()).map_err(js_error)?;
        let volume_type_name = request["volumeType"]
            .as_str()
            .ok_or_else(|| js_error("missing volumeType".to_owned()))?;
        self.session
            .add_part(
                (object, instance),
                shape(type_name)?,
                &size,
                part_type(volume_type_name)?,
            )
            .map_err(js_error)
    }

    /// Ask the core whether `setPartType` would change anything before a snapshot.
    #[wasm_bindgen(js_name = checkPartType)]
    pub fn check_part_type(&self, selection_json: &str, target: &str) -> Result<bool, JsValue> {
        let selection: Vec<(usize, usize)> =
            serde_json::from_str(selection_json).map_err(js_error)?;
        self.session
            .check_part_type(&selection, part_type(target)?)
            .map_err(js_error)
    }

    /// `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6193`): selection is JSON
    /// `[[object, volume], ...]`.
    #[wasm_bindgen(js_name = setPartType)]
    pub fn set_part_type(&mut self, selection_json: &str, target: &str) -> Result<bool, JsValue> {
        let selection: Vec<(usize, usize)> =
            serde_json::from_str(selection_json).map_err(js_error)?;
        self.session
            .set_part_type(&selection, part_type(target)?)
            .map_err(js_error)
    }
    /// Object menu Transform ▸ Convert units (`Plater::convert_unit`, `Plater.cpp:19499-19529`):
    /// `objects` are scene object indexes, `volumes` volume indexes when parts are selected.
    #[wasm_bindgen(js_name = convertUnitQuestions)]
    pub fn convert_unit_questions(
        &self,
        objects: Vec<usize>,
        volumes: Vec<usize>,
        conversion: &str,
    ) -> Result<String, JsValue> {
        let conversion = conversion_type(conversion)?;
        let questions = self
            .session
            .convert_unit_questions(&objects, &volumes, conversion)
            .map_err(js_error)?;
        serde_json::to_string(&questions).map_err(js_error)
    }

    #[wasm_bindgen(js_name = convertUnits)]
    pub fn convert_units(
        &mut self,
        objects: Vec<usize>,
        volumes: Vec<usize>,
        conversion: &str,
        answers_json: &str,
    ) -> Result<bool, JsValue> {
        let conversion = conversion_type(conversion)?;
        let answers: Vec<bool> = serde_json::from_str(answers_json).map_err(js_error)?;
        self.session
            .convert_units(&objects, &volumes, conversion, &answers)
            .map_err(js_error)
    }
}

fn conversion_type(conversion: &str) -> Result<ares_core::ConversionType, JsValue> {
    serde_json::from_value(serde_json::Value::String(conversion.to_owned()))
        .map_err(|_| js_error(format!("unknown unit conversion {conversion}")))
}
