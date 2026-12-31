//! STEP CAD input transport with tessellation options (`Model::read_from_step`,
//! `OrcaSlicer/src/slic3r/GUI/StepMeshDialog.{hpp,cpp}`).

use ares_core::{CadImportOptions, ProfileSliceRequest, SliceError};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};
use crate::profiles::{PresetCatalog, ProfileSliceOptions};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepImportJson {
    filename: String,
    linear_deflection: f64,
    angle_deflection: f64,
    split_compound: bool,
}

impl StepImportJson {
    fn parse(json: &str) -> Result<(String, CadImportOptions), SliceError> {
        let parsed: Self = serde_json::from_str(json)
            .map_err(|error| SliceError::InvalidInput(format!("invalid STEP options: {error}")))?;
        Ok((
            parsed.filename,
            CadImportOptions {
                linear_deflection: parsed.linear_deflection,
                angle_deflection: parsed.angle_deflection,
                split_compound: parsed.split_compound,
            },
        ))
    }
}

impl PlaterSession {
    /// Native-testable STEP loader with explicit `CadImportOptions`.
    pub fn from_step_bytes(
        input: &[u8],
        filename: String,
        options: CadImportOptions,
    ) -> Result<Self, SliceError> {
        let session = ares_core::PlaterSession::load_step(input, &filename, options)?;
        Ok(Self {
            session,
            filename,
            calibration_edits: None,
            hand_over: Default::default(),
        })
    }

    /// Native-testable STEP loader accepting the `StepMeshDialog` camelCase JSON payload.
    pub fn from_step_json(input: &[u8], import_json: &str) -> Result<Self, SliceError> {
        let (filename, options) = StepImportJson::parse(import_json)?;
        Self::from_step_bytes(input, filename, options)
    }
}

/// Loads STEP solid meshes from the STEP module with `StepMeshDialog` options
/// into a plater session.
#[wasm_bindgen(js_name = createPlaterSessionFromStep)]
pub fn create_plater_session_from_step(
    names_json: String,
    points: Vec<f64>,
    triangle_counts: Vec<u32>,
    import_json: String,
) -> Result<PlaterSession, JsValue> {
    let (filename, cad_options) = StepImportJson::parse(&import_json).map_err(js_error)?;
    cad_options
        .validate()
        .map_err(ares_core::SliceError::from)
        .map_err(js_error)?;
    let meshes =
        crate::step_data::step_meshes(&names_json, &points, &triangle_counts).map_err(js_error)?;
    let session =
        ares_core::PlaterSession::load_step_meshes(meshes, &filename).map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: None,
        hand_over: Default::default(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepProfilesJson {
    step_import: String,
    selection: String,
    options: String,
}

/// Loads STEP solid meshes from the STEP module with `StepMeshDialog` options
/// and selected presets onto the printer's bed.
#[wasm_bindgen(js_name = createPlaterSessionFromStepWithProfiles)]
pub fn create_plater_session_from_step_with_profiles(
    names_json: String,
    points: Vec<f64>,
    triangle_counts: Vec<u32>,
    request_json: String,
    catalog: &PresetCatalog,
) -> Result<PlaterSession, JsValue> {
    let parsed: StepProfilesJson = serde_json::from_str(&request_json)
        .map_err(|error| SliceError::InvalidInput(format!("invalid STEP profile request: {error}")))
        .map_err(js_error)?;
    let (filename, cad_options) = StepImportJson::parse(&parsed.step_import).map_err(js_error)?;
    cad_options
        .validate()
        .map_err(ares_core::SliceError::from)
        .map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&parsed.options).map_err(js_error)?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &parsed.selection,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    let meshes =
        crate::step_data::step_meshes(&names_json, &points, &triangle_counts).map_err(js_error)?;
    let session = crate::poll_ready(ares_core::PlaterSession::load_step_meshes_with_profiles(
        meshes, &filename, request,
    ))
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: None,
        hand_over: Default::default(),
    })
}
