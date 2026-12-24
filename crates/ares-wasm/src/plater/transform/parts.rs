use ares_core::plater::{
    AlignParent, AlignType, DistributeType, PartsAlign, PartsDistribute, PartsSelectionMode,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::coordinates::coordinate_type;
use super::{PlaterSession, js_error};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AlignPartsJson {
    volumes: Vec<usize>,
    mode: u32,
    align_type: u32,
    parent: u32,
    coordinates: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DistributePartsJson {
    volumes: Vec<usize>,
    mode: u32,
    distribute_type: u32,
    coordinates: String,
}

pub(super) fn parts_mode(code: u32) -> Result<PartsSelectionMode, JsValue> {
    match code {
        0 => Ok(PartsSelectionMode::Instance),
        1 => Ok(PartsSelectionMode::Volume),
        other => Err(js_error(format!("unknown parts selection mode {other}"))),
    }
}

pub(super) fn align_type(code: u32) -> Result<AlignType, JsValue> {
    match code {
        0 => Ok(AlignType::YMin),
        1 => Ok(AlignType::YMax),
        2 => Ok(AlignType::XMin),
        3 => Ok(AlignType::XMax),
        4 => Ok(AlignType::XCenter),
        5 => Ok(AlignType::YCenter),
        6 => Ok(AlignType::ZMin),
        7 => Ok(AlignType::ZMax),
        8 => Ok(AlignType::ZCenter),
        other => Err(js_error(format!("unknown align type {other}"))),
    }
}

pub(super) fn align_parent(code: u32) -> Result<AlignParent, JsValue> {
    match code {
        0 => Ok(AlignParent::Selection),
        1 => Ok(AlignParent::Plate),
        other => Err(js_error(format!("unknown align parent {other}"))),
    }
}

pub(super) fn distribute_type(code: u32) -> Result<DistributeType, JsValue> {
    match code {
        0 => Ok(DistributeType::X),
        1 => Ok(DistributeType::Y),
        2 => Ok(DistributeType::Z),
        other => Err(js_error(format!("unknown distribute type {other}"))),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The parts-mode align item (`GLGizmoAlignment.cpp:136-445`): `optionsJson`
    /// carries the selected `volumes`, `mode` (0 instance, 1 volume), `alignType`
    /// (the `align` codes), `parent` (0 selection, 1 parent object) and `coordinates`.
    #[wasm_bindgen(js_name = alignParts)]
    pub fn align_parts(
        &mut self,
        object: usize,
        instance: usize,
        options_json: &str,
    ) -> Result<(), JsValue> {
        let options: AlignPartsJson = serde_json::from_str(options_json).map_err(js_error)?;
        let align = PartsAlign {
            align_type: align_type(options.align_type)?,
            parent: align_parent(options.parent)?,
            coordinates: coordinate_type(&options.coordinates)?,
        };
        self.session
            .align_parts(
                (object, instance),
                &options.volumes,
                parts_mode(options.mode)?,
                align,
            )
            .map_err(js_error)
    }

    /// The parts-mode distribute item (`GLGizmoAlignment.cpp:447-531`):
    /// `optionsJson` carries the selected `volumes`, `mode` (0 instance, 1 volume),
    /// `distributeType` (the `distribute` codes) and `coordinates`.
    #[wasm_bindgen(js_name = distributeParts)]
    pub fn distribute_parts(
        &mut self,
        object: usize,
        instance: usize,
        options_json: &str,
    ) -> Result<(), JsValue> {
        let options: DistributePartsJson = serde_json::from_str(options_json).map_err(js_error)?;
        self.session
            .distribute_parts(
                (object, instance),
                &options.volumes,
                parts_mode(options.mode)?,
                PartsDistribute {
                    distribute_type: distribute_type(options.distribute_type)?,
                    coordinates: coordinate_type(&options.coordinates)?,
                },
            )
            .map_err(js_error)
    }
}
