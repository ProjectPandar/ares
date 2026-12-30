//! Bed Shape dialog binding: `BedShapeDialog.cpp` shape model and STL contour.
use ares_core::{BedShapeAccept, BedShapeDialog, BedShapePage};
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn js_error(error: impl ToString) -> JsValue {
    JsValue::from_str(&error.to_string())
}

#[derive(Serialize)]
struct Response<'a> {
    state: &'a BedShapeDialog,
    message: Option<&'a str>,
    accept: Option<BedShapeAccept>,
}

fn response(
    dialog: &BedShapeDialog,
    message: Option<&str>,
    accept: Option<BedShapeAccept>,
) -> String {
    serde_json::to_string(&Response {
        state: dialog,
        message,
        accept,
    })
    .expect("bed shape response serialization")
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

    pub fn state(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.dialog).map_err(js_error)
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
