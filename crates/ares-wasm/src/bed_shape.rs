//! Bed Shape dialog binding: `BedShapeDialog.cpp` shape model and STL contour.
use ares_core::{BedShapeDialog, BedShapePage};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum BedShapeOperation {
    SetPage { page: BedShapePage },
    SetRectSize { x: String, y: String },
    SetRectOrigin { x: String, y: String },
    SetDiameter { text: String },
    LoadTexture { value: String },
    RemoveTexture,
    LoadModel { value: String },
    RemoveModel,
    Accept,
}

fn state_value(dialog: &BedShapeDialog) -> Result<Value, String> {
    let mut value = serde_json::to_value(dialog).map_err(|e| e.to_string())?;
    if let Some(object) = value.as_object_mut() {
        object.insert("pageName".to_owned(), json!(dialog.page_name()));
    }
    Ok(value)
}

fn response(
    dialog: &BedShapeDialog,
    message: Option<&str>,
    accept: Option<ares_core::BedShapeAccept>,
) -> Result<String, String> {
    let mut object = Map::new();
    object.insert("state".to_owned(), state_value(dialog)?);
    object.insert("message".to_owned(), json!(message));
    object.insert(
        "accept".to_owned(),
        serde_json::to_value(accept).map_err(|e| e.to_string())?,
    );
    serde_json::to_string(&Value::Object(object)).map_err(|e| e.to_string())
}

fn parse_dialog(state_json: &str) -> Result<BedShapeDialog, String> {
    serde_json::from_str(state_json).map_err(|e| e.to_string())
}

pub fn bed_shape_create_json(
    points_json: &str,
    texture: &str,
    model: &str,
) -> Result<String, String> {
    let points: Vec<[f64; 2]> = serde_json::from_str(points_json).map_err(|e| e.to_string())?;
    let dialog = BedShapeDialog::new(&points, texture, model);
    state_value(&dialog).and_then(|value| serde_json::to_string(&value).map_err(|e| e.to_string()))
}

#[wasm_bindgen(js_name = bedShapeCreate)]
pub fn bed_shape_create(points_json: &str, texture: &str, model: &str) -> Result<String, JsValue> {
    bed_shape_create_json(points_json, texture, model).map_err(|error| JsValue::from_str(&error))
}

pub fn bed_shape_request_json(state_json: &str, request_json: &str) -> Result<String, String> {
    let mut dialog = parse_dialog(state_json)?;
    let request: BedShapeOperation =
        serde_json::from_str(request_json).map_err(|e| e.to_string())?;
    let mut accept = None;
    let message = match request {
        BedShapeOperation::SetPage { page } => {
            dialog.set_page(page);
            None
        }
        BedShapeOperation::SetRectSize { x, y } => {
            dialog.set_rect_size(&x, &y).map(|error| error.message())
        }
        BedShapeOperation::SetRectOrigin { x, y } => {
            dialog.set_rect_origin(&x, &y).map(|error| error.message())
        }
        BedShapeOperation::SetDiameter { text } => {
            dialog.set_diameter(&text).map(|error| error.message())
        }
        BedShapeOperation::LoadTexture { value } => dialog
            .load_texture(&value)
            .err()
            .map(|error| error.message()),
        BedShapeOperation::RemoveTexture => {
            dialog.remove_texture();
            None
        }
        BedShapeOperation::LoadModel { value } => {
            dialog.load_model(&value).err().map(|error| error.message())
        }
        BedShapeOperation::RemoveModel => {
            dialog.remove_model();
            None
        }
        BedShapeOperation::Accept => {
            accept = dialog.accept();
            None
        }
    };
    response(&dialog, message, accept)
}

#[wasm_bindgen(js_name = bedShapeRequest)]
pub fn bed_shape_request(state_json: &str, request_json: &str) -> Result<String, JsValue> {
    bed_shape_request_json(state_json, request_json).map_err(|error| JsValue::from_str(&error))
}

pub fn bed_shape_load_stl_json(
    state_json: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let mut dialog = parse_dialog(state_json)?;
    let message = dialog
        .load_stl(filename, bytes)
        .err()
        .map(|error| error.message());
    response(&dialog, message, None)
}

#[wasm_bindgen(js_name = bedShapeLoadStl)]
pub fn bed_shape_load_stl(
    state_json: &str,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<String, JsValue> {
    bed_shape_load_stl_json(state_json, filename, &bytes).map_err(|error| JsValue::from_str(&error))
}
