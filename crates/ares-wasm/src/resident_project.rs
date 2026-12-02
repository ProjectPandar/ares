use ares_core::{PresetCatalogHandle, ResidentProjectSlice};
use ares_plugin_host::{
    MAX_GCODE_BYTES, PluginDeclaration, gcode_attachment_revision, load_gcode_plugin,
};
use wasm_bindgen::prelude::*;

use crate::SliceOutput;

#[wasm_bindgen]
pub struct ResidentProject {
    session: ResidentProjectSlice,
}

#[wasm_bindgen]
impl ResidentProject {
    #[wasm_bindgen(constructor)]
    pub fn new(
        input: Vec<u8>,
        plate: Option<u32>,
        catalog_json: Option<String>,
    ) -> Result<Self, JsValue> {
        let catalog = catalog_json
            .as_deref()
            .map(PresetCatalogHandle::from_json)
            .transpose()
            .map_err(crate::slice_error_js)?;
        Ok(Self {
            session: ResidentProjectSlice::new(input, plate, catalog, MAX_GCODE_BYTES),
        })
    }

    #[wasm_bindgen(js_name = replaceGCodePlugin)]
    pub fn replace_gcode_plugin(
        &mut self,
        module_bytes: &[u8],
        declaration_json: &str,
    ) -> Result<String, JsValue> {
        let bytes = declaration_json.as_bytes();
        let capability = PluginDeclaration::from_json(bytes)
            .and_then(|declaration| load_gcode_plugin(module_bytes, declaration))
            .map_err(|error| js_sys::Error::new(&error.to_string()))?;
        self.session
            .replace_final_hook(Some(capability))
            .map_err(crate::slice_error_js)?;
        Ok(gcode_attachment_revision(module_bytes, bytes))
    }

    #[wasm_bindgen(js_name = clearGCodePlugin)]
    pub fn clear_gcode_plugin(&mut self) -> Result<(), JsValue> {
        self.session
            .replace_final_hook(None)
            .map_err(crate::slice_error_js)
    }

    pub fn slice(&mut self, overrides_json: &str) -> Result<ResidentSliceOutput, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json))
            .map_err(|error| JsValue::from_str(&error))?;
        let result = crate::poll_ready(self.session.slice(overrides))
            .map_err(|error| JsValue::from_str(&error))?
            .map_err(crate::slice_error_js)?;
        let output =
            SliceOutput::from_processed(result.output).with_custom_gcodes(&result.custom_gcodes);
        Ok(ResidentSliceOutput {
            output,
            reused_export: result.reused_export,
        })
    }
}

#[wasm_bindgen]
pub struct ResidentSliceOutput {
    output: SliceOutput,
    #[wasm_bindgen(js_name = reusedExport)]
    pub reused_export: bool,
}

#[wasm_bindgen]
impl ResidentSliceOutput {
    #[wasm_bindgen(js_name = intoOutput)]
    pub fn into_output(self) -> SliceOutput {
        self.output
    }
}
