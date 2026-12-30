//! Bed Shape dialog binding: `BedShapeDialog.cpp` shape model and STL contour.
use ares_core::{BedShapeAccept, BedShapeDialog, BedShapePage};
use wasm_bindgen::prelude::*;

fn js_error(error: impl ToString) -> JsValue {
    JsValue::from_str(&error.to_string())
}

fn text(value: &str) -> String {
    serde_json::to_string(value).expect("string serialization")
}

fn points(points: &[[f64; 2]]) -> String {
    serde_json::to_string(points).expect("point serialization")
}

fn page_name(page: BedShapePage) -> &'static str {
    match page {
        BedShapePage::Rectangle => "rectangle",
        BedShapePage::Circle => "circle",
        BedShapePage::Custom => "custom",
    }
}

fn state(dialog: &BedShapeDialog) -> String {
    format!(
        "{{\"page\":\"{}\",\"pageName\":{},\"rectSizeText\":[{},{}],\"rectOriginText\":[{},{}],\"diameterText\":{},\"texture\":{},\"model\":{},\"loadedShape\":{},\"shape\":{}}}",
        page_name(dialog.page()),
        text(dialog.page_name()),
        text(&dialog.rect_size_text()[0]),
        text(&dialog.rect_size_text()[1]),
        text(&dialog.rect_origin_text()[0]),
        text(&dialog.rect_origin_text()[1]),
        text(dialog.diameter_text()),
        text(dialog.texture()),
        text(dialog.model()),
        points(dialog.loaded_shape()),
        points(dialog.shape()),
    )
}

fn accept(value: &BedShapeAccept) -> String {
    format!(
        "{{\"printableArea\":{},\"bedCustomTexture\":{},\"bedCustomModel\":{}}}",
        points(&value.printable_area),
        text(&value.bed_custom_texture),
        text(&value.bed_custom_model),
    )
}

fn response(
    dialog: &BedShapeDialog,
    message: Option<&str>,
    accepted: Option<BedShapeAccept>,
) -> String {
    let message = message.map(text).unwrap_or_else(|| "null".to_owned());
    let accepted = accepted
        .map(|value| accept(&value))
        .unwrap_or_else(|| "null".to_owned());
    format!(
        "{{\"state\":{},\"message\":{message},\"accept\":{accepted}}}",
        state(dialog)
    )
}

#[wasm_bindgen]
pub struct BedShapeSession {
    dialog: BedShapeDialog,
}

#[wasm_bindgen]
impl BedShapeSession {
    #[wasm_bindgen(constructor)]
    pub fn new(points_json: &str, texture: &str, model: &str) -> Result<BedShapeSession, JsValue> {
        let points: Vec<[f64; 2]> = serde_json::from_str(points_json).map_err(js_error)?;
        Ok(Self {
            dialog: BedShapeDialog::new(&points, texture, model),
        })
    }

    pub fn state(&self) -> String {
        state(&self.dialog)
    }

    pub fn request(&mut self, operation: &str, a: &str, b: &str) -> Result<String, JsValue> {
        let mut accepted = None;
        let message = match operation {
            "setPage" => {
                let page = match a {
                    "rectangle" => BedShapePage::Rectangle,
                    "circle" => BedShapePage::Circle,
                    "custom" => BedShapePage::Custom,
                    _ => return Err(js_error("unknown bed shape page")),
                };
                self.dialog.set_page(page);
                None
            }
            "setRectSize" => self.dialog.set_rect_size(a, b).map(|error| error.message()),
            "setRectOrigin" => self
                .dialog
                .set_rect_origin(a, b)
                .map(|error| error.message()),
            "setDiameter" => self.dialog.set_diameter(a).map(|error| error.message()),
            "loadTexture" => self
                .dialog
                .load_texture(a)
                .err()
                .map(|error| error.message()),
            "removeTexture" => {
                self.dialog.remove_texture();
                None
            }
            "loadModel" => self.dialog.load_model(a).err().map(|error| error.message()),
            "removeModel" => {
                self.dialog.remove_model();
                None
            }
            "accept" => {
                accepted = self.dialog.accept();
                None
            }
            _ => return Err(js_error("unknown bed shape operation")),
        };
        Ok(response(&self.dialog, message, accepted))
    }

    pub fn load_stl(&mut self, filename: &str, bytes: Vec<u8>) -> Result<String, JsValue> {
        let message = self
            .dialog
            .load_stl(filename, &bytes)
            .err()
            .map(|error| error.message());
        Ok(response(&self.dialog, message, None))
    }
}

pub fn bed_shape_create_json(
    points_json: &str,
    texture: &str,
    model: &str,
) -> Result<String, String> {
    let points: Vec<[f64; 2]> = serde_json::from_str(points_json).map_err(|e| e.to_string())?;
    Ok(state(&BedShapeDialog::new(&points, texture, model)))
}

pub fn bed_shape_request_json(
    points_json: &str,
    texture: &str,
    model: &str,
    request: (&str, &str, &str),
) -> Result<String, String> {
    let mut session = BedShapeSession::new(points_json, texture, model)
        .map_err(|_| "invalid points".to_owned())?;
    session
        .request(request.0, request.1, request.2)
        .map_err(|_| "invalid bed shape request".to_owned())
}

pub fn bed_shape_load_stl_json(
    points_json: &str,
    texture: &str,
    model: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let mut session = BedShapeSession::new(points_json, texture, model)
        .map_err(|_| "invalid points".to_owned())?;
    session
        .load_stl(filename, bytes.to_vec())
        .map_err(|_| "invalid bed shape request".to_owned())
}
