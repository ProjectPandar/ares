//! Window STL and 3MF exports from a plater session.

use std::io::{Cursor, Write};

use ares_core::{GuiProfileSliceRequest, ProfileSliceRequest, WindowStlTarget};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Runs the core window STL export and returns
    /// `{bytes, names, notices}`. `targets_json` is null for the File menu
    /// all-objects rows and a JSON list of `WindowStlTarget` for selection
    /// rows; `selection_json` is the current selection used for the native
    /// suggested filename. `multiStls` output is returned as one deterministic
    /// stored ZIP.
    #[wasm_bindgen(js_name = exportStl)]
    pub fn export_stl(
        &self,
        targets_json: Option<String>,
        selection_json: Option<String>,
        multi_stls: bool,
    ) -> Result<JsValue, JsValue> {
        let parse = |json: Option<&str>| -> Result<Vec<WindowStlTarget>, JsValue> {
            match json.map(str::trim) {
                Some(value) if !value.is_empty() => serde_json::from_str(value).map_err(js_error),
                _ => Ok(Vec::new()),
            }
        };
        let selection = parse(selection_json.as_deref())?;
        let export = match targets_json.as_deref().map(str::trim) {
            Some(json) if !json.is_empty() => {
                let targets = parse(Some(json))?;
                self.session
                    .export_stl_selection(&self.filename, &targets, multi_stls)
                    .map_err(js_error)?
            }
            _ => self
                .session
                .export_stl_all(&self.filename, &selection, multi_stls)
                .map_err(js_error)?,
        };
        window_export_result(export, multi_stls)
    }

    /// Runs the core window DRC export with `drc_bits` and returns
    /// `{bytes, names, notices}`; `multiDrcs` output is one stored ZIP.
    #[wasm_bindgen(js_name = exportDrc)]
    pub fn export_drc(
        &self,
        targets_json: Option<String>,
        selection_json: Option<String>,
        multi_drcs: bool,
        bits: i32,
    ) -> Result<JsValue, JsValue> {
        let parse = |json: Option<&str>| -> Result<Vec<WindowStlTarget>, JsValue> {
            match json.map(str::trim) {
                Some(value) if !value.is_empty() => serde_json::from_str(value).map_err(js_error),
                _ => Ok(Vec::new()),
            }
        };
        let selection = parse(selection_json.as_deref())?;
        let export = match targets_json.as_deref().map(str::trim) {
            Some(json) if !json.is_empty() => {
                let targets = parse(Some(json))?;
                self.session
                    .export_drc_selection(&self.filename, &targets, multi_drcs, bits)
                    .map_err(js_error)?
            }
            _ => self
                .session
                .export_drc_all(&self.filename, &selection, multi_drcs, bits)
                .map_err(js_error)?,
        };
        window_export_result(export, multi_drcs)
    }
}

fn window_export_result(
    export: ares_core::WindowStlExport,
    multi: bool,
) -> Result<JsValue, JsValue> {
    let names: Vec<&str> = export.files.iter().map(|file| file.name.as_str()).collect();
    let bytes = if multi {
        stored_zip(&export.files).map_err(js_error)?
    } else {
        export
            .files
            .first()
            .map(|file| file.bytes.clone())
            .unwrap_or_default()
    };
    let object = js_sys::Object::new();
    let bytes = js_sys::Uint8Array::from(bytes.as_slice());
    set(&object, "bytes", bytes.as_ref())?;
    set(&object, "names", &serde_array(&names))?;
    set(&object, "notices", &serde_array(&export.notices))?;
    Ok(object.into())
}

fn serde_array(values: &[impl AsRef<str>]) -> js_sys::Array {
    let array = js_sys::Array::new();
    for value in values {
        array.push(&JsValue::from_str(value.as_ref()));
    }
    array
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
    js_sys::Reflect::set(object, &JsValue::from_str(key), value).map(|_| ())
}

fn stored_zip(files: &[ares_core::WindowStlFile]) -> Result<Vec<u8>, String> {
    let options = zip::write::SimpleFileOptions::default()
        .last_modified_time(zip::DateTime::default())
        .compression_method(zip::CompressionMethod::Stored);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for file in files {
        writer
            .start_file(file.name.as_str(), options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(&file.bytes)
            .map_err(|error| error.to_string())?;
    }
    let cursor = writer.finish().map_err(|error| error.to_string())?;
    Ok(cursor.into_inner())
}

impl PlaterSession {
    /// The same sliced-file export as `exportSlicedFile`, for native callers.
    pub fn export_sliced_file_bytes(
        &self,
        overrides: &ares_core::ConfigOverrides,
        plates: Vec<(u32, Vec<u8>)>,
    ) -> Result<Vec<u8>, ares_core::SliceError> {
        self.session.export_gcode_3mf(overrides, plates)
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// File > `Export plate sliced file...` / `Export all plate sliced file...`
    /// (`Plater::export_gcode_3mf`, `Plater.cpp:19666-19749` at v2.5.5):
    /// packages the session's stored slice facts and the caller's per-plate G-code.
    #[wasm_bindgen(js_name = exportSlicedFile)]
    pub fn export_sliced_file(
        &self,
        overrides_json: Option<String>,
        plates: js_sys::Array,
        pictures_meta_json: Option<String>,
        pictures_pixels: Option<Vec<u8>>,
    ) -> Result<Vec<u8>, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let pictures = super::pictures::parse(pictures_meta_json.as_deref(), pictures_pixels)
            .map_err(js_error)?;
        self.session
            .export_gcode_3mf_with_pictures(&overrides, sliced_plates(plates)?, pictures.as_ref())
            .map_err(js_error)
    }

    /// The sliced-file export composed with the selected presets; `request_json` is the JSON
    /// `[selection, options]` pair.
    #[wasm_bindgen(js_name = exportSlicedFileWithProfiles)]
    pub fn export_sliced_file_with_profiles(
        &self,
        catalog: &PresetCatalog,
        request_json: &str,
        plates: js_sys::Array,
        pictures: Option<js_sys::Array>,
    ) -> Result<Vec<u8>, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        let pictures = super::pictures::parse_js(pictures).map_err(js_error)?;
        self.session
            .export_gcode_3mf_with_profiles_and_pictures(
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: &self.filename,
                    catalog_json: catalog.catalog_json(),
                    selection_json: &selection,
                    plate: None,
                    overrides: &overrides,
                    placement: ares_core::Placement::None,
                }),
                sliced_plates(plates)?,
                pictures.as_ref(),
            )
            .map_err(js_error)
    }
}

/// The caller's `[plate_id, gcode]` pairs.
fn sliced_plates(plates: js_sys::Array) -> Result<Vec<(u32, Vec<u8>)>, JsValue> {
    use wasm_bindgen::JsCast;
    plates
        .iter()
        .map(|item| {
            let pair = item
                .dyn_into::<js_sys::Array>()
                .map_err(|_| js_error("each sliced plate must be [plate_id, gcode]"))?;
            let id = pair
                .get(0)
                .as_f64()
                .ok_or_else(|| js_error("missing plate id"))? as u32;
            let gcode = pair
                .get(1)
                .dyn_into::<js_sys::Uint8Array>()
                .map_err(|_| js_error("missing plate gcode"))?
                .to_vec();
            Ok((id, gcode))
        })
        .collect()
}

#[wasm_bindgen]
impl PlaterSession {
    /// File > `Export Generic 3MF...` (`Plater::export_core_3mf`): the
    /// project archive with one unsplit root model.
    #[wasm_bindgen(js_name = exportGeneric3mf)]
    pub fn export_generic_3mf(
        &self,
        overrides_json: Option<String>,
        pictures_meta_json: Option<String>,
        pictures_pixels: Option<Vec<u8>>,
    ) -> Result<Vec<u8>, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let pictures = super::pictures::parse(pictures_meta_json.as_deref(), pictures_pixels)
            .map_err(js_error)?;
        self.session
            .export_generic_3mf_with_pictures(&overrides, pictures.as_ref())
            .map_err(js_error)
    }

    /// Generic 3MF export composed with the selected presets.
    #[wasm_bindgen(js_name = exportGeneric3mfWithProfiles)]
    pub fn export_generic_3mf_with_profiles(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
        pictures: Option<js_sys::Array>,
    ) -> Result<Vec<u8>, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let pictures = super::pictures::parse_js(pictures).map_err(js_error)?;
        self.session
            .export_generic_3mf_with_profiles_and_pictures(
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: &self.filename,
                    catalog_json: catalog.catalog_json(),
                    selection_json: &selection_json,
                    plate: None,
                    overrides: &overrides,
                    placement: ares_core::Placement::None,
                }),
                pictures.as_ref(),
            )
            .map_err(js_error)
    }
}
