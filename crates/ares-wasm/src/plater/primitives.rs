//! Add Primitive bindings for the plater session (`ObjectList::load_shape_object`,
//! `GUI_ObjectList.cpp:2547-2805`).

use ares_core::{PartType, PrimitiveShape, PrimitiveSizeField, ProjectVolumeType};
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

pub(crate) fn volume_type(name: &str) -> Result<ProjectVolumeType, JsValue> {
    Ok(match name {
        "ModelPart" => ProjectVolumeType::ModelPart,
        "NegativeVolume" => ProjectVolumeType::NegativeVolume,
        "ParameterModifier" => ProjectVolumeType::ParameterModifier,
        "SupportBlocker" => ProjectVolumeType::SupportBlocker,
        "SupportEnforcer" => ProjectVolumeType::SupportEnforcer,
        _ => return Err(js_error(format!("unknown volume type {name}"))),
    })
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
                volume_type(volume_type_name)?,
            )
            .map_err(js_error)
    }

    /// `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6193`): selection is JSON
    /// `[[object, volume], ...]`.
    #[wasm_bindgen(js_name = setPartType)]
    pub fn set_part_type(&mut self, selection_json: &str, target: &str) -> Result<bool, JsValue> {
        let selection: Vec<(usize, usize)> =
            serde_json::from_str(selection_json).map_err(js_error)?;
        let target = PartType::from_name(target)
            .ok_or_else(|| js_error(format!("unknown part type {target}")))?;
        self.session
            .set_part_type(&selection, target)
            .map_err(js_error)
    }
}
