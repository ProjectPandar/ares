//! Add Models / Load part file bindings around the named model-file boundary.

use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::model_file::{ModelFileHandle, PreparedGeometry};
use crate::{GeometryFileBatch, ModelFileBatch};

use super::PlaterSession;
use super::primitives::part_type;

#[wasm_bindgen]
impl PlaterSession {
    /// Finish an already parsed model file into this open plater and return
    /// the layout JSON (`Plater::load_files` + `load_model_objects`).
    #[wasm_bindgen(js_name = addModelFiles)]
    pub fn add_model_files(
        &mut self,
        batch: &mut ModelFileBatch,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<String, JsValue> {
        let files = batch.take_files();
        if files.len() == 1 && !merge_files {
            let (loaded, decisions) = files.into_iter().next().expect("one file");
            self.session
                .add_model_file(loaded, decisions, auto_drop)
                .map_err(super::js_error)?;
        } else {
            self.session
                .add_model_files(files, merge_files, auto_drop)
                .map_err(super::js_error)?;
        }
        self.layout()
    }

    /// Step (a) of geometry add: prepare final objects and the `Object too
    /// large` questions for the current bed.
    #[wasm_bindgen(js_name = prepareGeometryFiles)]
    pub fn prepare_geometry_files(
        &self,
        batch: &mut GeometryFileBatch,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<PreparedGeometry, JsValue> {
        let files = batch.take_files();
        let prepared = self
            .session
            .prepare_geometry_files(files, merge_files, auto_drop)
            .map_err(super::js_error)?;
        Ok(PreparedGeometry::new(prepared))
    }

    /// Step (b): add the prepared objects with one answer per question and
    /// return the layout JSON (`Plater::load_files` + `load_model_objects`).
    #[wasm_bindgen(js_name = addGeometryFiles)]
    pub fn add_geometry_files(
        &mut self,
        prepared: &mut PreparedGeometry,
        answers_json: String,
    ) -> Result<String, JsValue> {
        let answers: Vec<bool> = serde_json::from_str(&answers_json)
            .map_err(|error| JsValue::from_str(&format!("invalid geometry answers: {error}")))?;
        let prepared = prepared.take()?;
        self.session
            .add_geometry_files(prepared, answers)
            .map_err(super::js_error)?;
        self.layout()
    }

    /// `Plater::priv::replace_volume_with_stl`: replace one volume with the loaded
    /// model file's single volume; returns "replaced" or "tooManyVolumes".
    #[wasm_bindgen(js_name = replaceVolumeWithModelFile)]
    pub fn replace_volume_with_model_file(
        &mut self,
        request_json: String,
        handle: &mut ModelFileHandle,
    ) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ReplaceRequest {
            object: usize,
            volume: usize,
            filename: String,
            keep_painting: bool,
        }
        let request: ReplaceRequest =
            serde_json::from_str(&request_json).map_err(super::js_error)?;
        let loaded = handle.take_loaded()?;
        let outcome = self
            .session
            .replace_volume_with_model(
                (request.object, request.volume),
                loaded,
                &request.filename,
                request.keep_painting,
            )
            .map_err(super::js_error)?;
        Ok(match outcome {
            ares_core::ReplaceVolumeOutcome::Replaced => "replaced".to_owned(),
            ares_core::ReplaceVolumeOutcome::TooManyVolumes => "tooManyVolumes".to_owned(),
        })
    }

    /// `ObjectList::load_modifier`: load one named model file as a volume on
    /// the selected object and return the layout JSON.
    #[wasm_bindgen(js_name = loadPartFile)]
    pub fn load_part_file(
        &mut self,
        object: usize,
        instance: usize,
        metadata_json: &str,
        input: Vec<u8>,
    ) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PartRequest {
            filename: String,
            volume_type: String,
        }
        let request: PartRequest = serde_json::from_str(metadata_json)
            .map_err(|error| JsValue::from_str(&format!("invalid part file request: {error}")))?;
        let part_type = part_type(&request.volume_type)?;
        self.session
            .load_part_file((object, instance), &request.filename, &input, part_type)
            .map_err(super::js_error)?;
        self.layout()
    }
    /// Object menu More ▸ Replace all with 3D files (`Plater::priv::replace_all_with_stl`):
    /// request JSON `{targets:[[object,volume],...], filenames:[...], keepPainting}`.
    #[wasm_bindgen(js_name = replaceAllVolumesWithModelFiles)]
    pub fn replace_all_volumes_with_model_files(
        &mut self,
        request_json: &str,
        batch: &mut ModelFileBatch,
    ) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Request {
            targets: Vec<(usize, usize)>,
            filenames: Vec<String>,
            keep_painting: bool,
        }
        let request: Request = serde_json::from_str(request_json).map_err(super::js_error)?;
        let loaded: Vec<_> = batch
            .take_files()
            .into_iter()
            .map(|(file, _)| file)
            .collect();
        if loaded.len() != request.filenames.len() {
            return Err(super::js_error(
                "replacement file count does not match".to_owned(),
            ));
        }
        let files: Vec<_> = request.filenames.into_iter().zip(loaded).collect();
        let statuses = self
            .session
            .replace_all_with_model_files(&request.targets, &files, request.keep_painting)
            .map_err(super::js_error)?;
        serde_json::to_string(&statuses).map_err(super::js_error)
    }
}
