//! STEP CAD input transport with tessellation options (`Model::read_from_step`,
//! `OrcaSlicer/src/slic3r/GUI/StepMeshDialog.{hpp,cpp}`).

use ares_core::{CadImportOptions, SliceError};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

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
        Ok(Self { session, filename })
    }

    /// Native-testable STEP loader accepting the `StepMeshDialog` camelCase JSON payload.
    pub fn from_step_json(input: &[u8], import_json: &str) -> Result<Self, SliceError> {
        let (filename, options) = StepImportJson::parse(import_json)?;
        Self::from_step_bytes(input, filename, options)
    }
}

/// Loads a STEP file with `StepMeshDialog` deflection/compound options into a plater session.
#[wasm_bindgen(js_name = createPlaterSessionFromStep)]
pub fn create_plater_session_from_step(
    input: Vec<u8>,
    import_json: String,
) -> Result<PlaterSession, JsValue> {
    PlaterSession::from_step_json(&input, &import_json).map_err(js_error)
}
