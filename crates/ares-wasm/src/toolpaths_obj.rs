//! `File > Export toolpaths as OBJ` browser binding: two files in one stored ZIP.

use std::io::{Cursor, Write};

use wasm_bindgen::prelude::*;

use crate::VertexBuffers;

/// `GCodeViewer::export_toolpaths_to_obj` (`GCodeViewer.cpp:3096-3110`) with
/// the browser's single download: `{bytes, names}` where bytes is a stored ZIP
/// with fixed timestamp holding the proposed `.obj` and its `.mtl`.
#[wasm_bindgen]
impl VertexBuffers {
    #[wasm_bindgen(js_name = exportToolpathsObj)]
    pub fn export_toolpaths_obj(&mut self, filename: &str) -> Result<JsValue, JsError> {
        let (obj_name, mtl_name) = split_names(filename);
        if self.viewer.get_extrusion_roles().next().is_none() {
            let object = js_sys::Object::new();
            let empty = js_sys::Uint8Array::new_with_length(0);
            set(&object, "bytes", empty.as_ref())?;
            set(&object, "names", &js_sys::Array::new())?;
            return Ok(object.into());
        }
        let files = ares_vgcode::export_toolpaths_obj(&mut self.viewer, filename);
        let bytes = stored_zip(&[(&obj_name, &files.obj), (&mtl_name, &files.mtl)])?;
        let object = js_sys::Object::new();
        let array = js_sys::Uint8Array::from(bytes.as_slice());
        set(&object, "bytes", array.as_ref())?;
        let names = js_sys::Array::new();
        names.push(&JsValue::from_str(&obj_name));
        names.push(&JsValue::from_str(&mtl_name));
        set(&object, "names", &names)?;
        Ok(object.into())
    }
}

fn split_names(filename: &str) -> (String, String) {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let stem = base.rsplit_once('.').map_or(base, |(stem, _)| stem);
    (format!("{stem}.obj"), format!("{stem}.mtl"))
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsError> {
    js_sys::Reflect::set(object, &JsValue::from_str(key), value)
        .map(|_| ())
        .map_err(|_| JsError::new("failed to build the export result object"))
}

fn stored_zip(files: &[(&str, &[u8])]) -> Result<Vec<u8>, JsError> {
    let options = zip::write::SimpleFileOptions::default()
        .last_modified_time(zip::DateTime::default())
        .compression_method(zip::CompressionMethod::Stored);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(*name, options).map_err(zip_error)?;
        writer.write_all(bytes).map_err(zip_error)?;
    }
    let cursor = writer.finish().map_err(zip_error)?;
    Ok(cursor.into_inner())
}

fn zip_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}
