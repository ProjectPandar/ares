//! Two-step browser model open: read once, keep the parsed value, then finish
//! after the window answers the unit/multipart questions.

use ares_core::{
    GeometryDecisions, LoadedModelFile, ModelFileDecisions, ModelUnitScale, finish_model_file,
    read_model_file, read_model_file_geometry, read_step_geometry, read_three_mf_geometry,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::SceneData;
use crate::scene;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DecisionsJson {
    #[serde(default)]
    unit_scale: Option<String>,
    #[serde(default)]
    merge_multipart: bool,
}

impl DecisionsJson {
    pub(crate) fn parse(json: &str) -> Result<ModelFileDecisions, JsValue> {
        let parsed: Self = serde_json::from_str(json).map_err(|error| {
            JsValue::from_str(&format!("invalid model file decisions: {error}"))
        })?;
        let unit_scale = match parsed.unit_scale.as_deref() {
            None | Some("none") => None,
            Some("meters") => Some(ModelUnitScale::Meters),
            Some("inches") => Some(ModelUnitScale::Inches),
            Some(other) => {
                return Err(crate::plater::js_error(format!(
                    "unknown model unit scale: {other}"
                )));
            }
        };
        Ok(ModelFileDecisions {
            unit_scale,
            merge_multipart: parsed.merge_multipart,
        })
    }
}

pub(crate) fn parse_decisions_json(json: &str) -> Result<ModelFileDecisions, JsValue> {
    DecisionsJson::parse(json)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GeometryDecisionsJson {
    #[serde(default)]
    unit_scale: Option<String>,
    #[serde(default)]
    merge_multipart: bool,
    #[serde(default)]
    scale_too_large: Vec<bool>,
}

impl GeometryDecisionsJson {
    fn parse(json: &str) -> Result<GeometryDecisions, JsValue> {
        let parsed: Self = serde_json::from_str(json)
            .map_err(|error| JsValue::from_str(&format!("invalid geometry decisions: {error}")))?;
        let unit_scale = match parsed.unit_scale.as_deref() {
            None | Some("none") => None,
            Some("meters") => Some(ModelUnitScale::Meters),
            Some("inches") => Some(ModelUnitScale::Inches),
            Some(other) => {
                return Err(crate::plater::js_error(format!(
                    "unknown model unit scale: {other}"
                )));
            }
        };
        Ok(GeometryDecisions {
            model: ModelFileDecisions {
                unit_scale,
                merge_multipart: parsed.merge_multipart,
            },
            scale_too_large: parsed.scale_too_large,
        })
    }
}

#[wasm_bindgen]
pub struct ModelFileHandle {
    loaded: Option<LoadedModelFile>,
    filename: String,
}

impl ModelFileHandle {
    pub(crate) fn take_loaded(&mut self) -> Result<LoadedModelFile, JsValue> {
        self.loaded
            .take()
            .ok_or_else(|| crate::plater::js_error("model file handle already finished"))
    }
}

#[wasm_bindgen(js_name = readModelFile)]
pub fn read_model_file_wasm(input: Vec<u8>, filename: String) -> Result<ModelFileHandle, JsValue> {
    let loaded = read_model_file(&filename, &input).map_err(crate::plater::js_error)?;
    Ok(ModelFileHandle {
        loaded: Some(loaded),
        filename: filename.clone(),
    })
}

/// Named model file with the `Object too large` answers for the current bed.
#[wasm_bindgen(js_name = readModelFileGeometry)]
pub fn read_model_file_geometry_wasm(
    input: Vec<u8>,
    filename: String,
    bed_x: f64,
    bed_y: f64,
) -> Result<ModelFileHandle, JsValue> {
    let loaded = read_model_file_geometry(&filename, &input, [bed_x, bed_y])
        .map_err(crate::plater::js_error)?;
    Ok(ModelFileHandle {
        loaded: Some(loaded),
        filename,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepGeometryJson {
    filename: String,
    linear_deflection: f64,
    angle_deflection: f64,
    split_compound: bool,
}

/// STEP geometry with `StepMeshDialog` options and the current bed size.
#[wasm_bindgen(js_name = readStepGeometry)]
pub fn read_step_geometry_wasm(
    input: Vec<u8>,
    import_json: String,
    bed_x: f64,
    bed_y: f64,
) -> Result<ModelFileHandle, JsValue> {
    let parsed: StepGeometryJson = serde_json::from_str(&import_json)
        .map_err(|error| JsValue::from_str(&format!("invalid STEP import options: {error}")))?;
    let options = ares_core::CadImportOptions {
        linear_deflection: parsed.linear_deflection,
        angle_deflection: parsed.angle_deflection,
        split_compound: parsed.split_compound,
    };
    let loaded = read_step_geometry(&input, &parsed.filename, options, [bed_x, bed_y])
        .map_err(crate::plater::js_error)?;
    Ok(ModelFileHandle {
        loaded: Some(loaded),
        filename: parsed.filename,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreeMfGeometryJson {
    filename: String,
    selection_json: String,
    options_json: String,
    bed_x: f64,
    bed_y: f64,
}

/// 3MF geometry (`LoadStrategy::LoadModel`) with current preset selection and
/// the `Object too large` answers for the current bed.
#[wasm_bindgen(js_name = readThreeMfGeometry)]
pub fn read_three_mf_geometry_wasm(
    input: Vec<u8>,
    catalog: &crate::profiles::PresetCatalog,
    request_json: String,
) -> Result<ModelFileHandle, JsValue> {
    let parsed: ThreeMfGeometryJson = serde_json::from_str(&request_json)
        .map_err(|error| JsValue::from_str(&format!("invalid 3MF geometry request: {error}")))?;
    let ThreeMfGeometryJson {
        filename,
        selection_json,
        options_json,
        bed_x,
        bed_y,
    } = parsed;
    let options = crate::profiles::ProfileSliceOptions::parse(&options_json)
        .map_err(crate::plater::js_error)?;
    let overrides = options.overrides();
    let request = ares_core::ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    };
    let loaded = crate::poll_ready(read_three_mf_geometry(
        input,
        &filename,
        request,
        [bed_x, bed_y],
    ))
    .map_err(crate::plater::js_error)?
    .map_err(crate::plater::js_error)?;
    Ok(ModelFileHandle {
        loaded: Some(loaded),
        filename,
    })
}

#[wasm_bindgen]
impl ModelFileHandle {
    /// Typed `ModelFileInfo` JSON; the window formats its own messages.
    pub fn info(&self) -> String {
        serde_json::to_string(self.loaded.as_ref().expect("read handle is live").info())
            .expect("model file info serializes")
    }

    /// Finish the already parsed value without reading the bytes again.
    pub fn finish(
        &mut self,
        decisions_json: String,
        preferred_orientation: f64,
        bed_x: f64,
        bed_y: f64,
    ) -> Result<SceneData, JsValue> {
        let decisions = DecisionsJson::parse(&decisions_json)?;
        let loaded = self
            .loaded
            .take()
            .ok_or_else(|| crate::plater::js_error("model file handle already finished"))?;
        let info = loaded.info().clone();
        let format = info.format.word();
        let project = finish_model_file(loaded, decisions, preferred_orientation, [bed_x, bed_y])
            .map_err(crate::plater::js_error)?;
        scene::pack_project_scene(
            &project,
            format,
            Vec::new(),
            scene::SceneExtras {
                filament_slots: None,
                model_file: Some(info),
                plate_rule_values: std::collections::BTreeMap::new(),
            },
        )
        .map_err(crate::plater::js_error)
    }

    /// Finish with the selected printer/process/filament presets, returning
    /// the editable plater session. The parsed model and question answers are
    /// used without reading the file again.
    #[wasm_bindgen(js_name = finishWithProfiles)]
    pub fn finish_with_profiles(
        &mut self,
        decisions_json: String,
        catalog: &crate::profiles::PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<crate::PlaterSession, JsValue> {
        let decisions = parse_decisions_json(&decisions_json)?;
        let loaded = self
            .loaded
            .take()
            .ok_or_else(|| crate::plater::js_error("model file handle already finished"))?;
        let filename = self.filename.clone();
        let options = crate::profiles::ProfileSliceOptions::parse(&options_json)
            .map_err(crate::plater::js_error)?;
        let overrides = options.overrides();
        let request = ares_core::GuiModelFileRequest {
            request: ares_core::ProfileSliceRequest {
                filename: &filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection_json,
                plate: options.plate,
                overrides: &overrides,
                placement: options.placement(),
            },
            decisions,
        };
        let session = ares_core::PlaterSession::load_loaded_model_with_profiles(&loaded, request)
            .map_err(crate::plater::js_error)?;
        Ok(crate::PlaterSession::from_core(session, filename))
    }
}

/// Parsed model files collected for one Add Models action.
#[wasm_bindgen]
pub struct ModelFileBatch {
    files: Vec<(LoadedModelFile, ModelFileDecisions)>,
}

#[wasm_bindgen]
impl ModelFileBatch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { files: Vec::new() }
    }

    pub fn push(
        &mut self,
        handle: &mut ModelFileHandle,
        decisions_json: String,
    ) -> Result<(), JsValue> {
        let decisions = DecisionsJson::parse(&decisions_json)?;
        self.files.push((handle.take_loaded()?, decisions));
        Ok(())
    }
}

impl Default for ModelFileBatch {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelFileBatch {
    pub(crate) fn take_files(&mut self) -> Vec<(LoadedModelFile, ModelFileDecisions)> {
        std::mem::take(&mut self.files)
    }
}

/// Geometry files collected for one add-to-open-plater action.
#[wasm_bindgen]
pub struct GeometryFileBatch {
    files: Vec<(LoadedModelFile, GeometryDecisions)>,
}

#[wasm_bindgen]
impl GeometryFileBatch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { files: Vec::new() }
    }

    pub fn push(
        &mut self,
        handle: &mut ModelFileHandle,
        decisions_json: String,
    ) -> Result<(), JsValue> {
        let decisions = GeometryDecisionsJson::parse(&decisions_json)?;
        self.files.push((handle.take_loaded()?, decisions));
        Ok(())
    }
}

impl Default for GeometryFileBatch {
    fn default() -> Self {
        Self::new()
    }
}

impl GeometryFileBatch {
    pub(crate) fn take_files(&mut self) -> Vec<(LoadedModelFile, GeometryDecisions)> {
        std::mem::take(&mut self.files)
    }
}
