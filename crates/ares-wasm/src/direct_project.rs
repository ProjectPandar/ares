use ares_core::{GenerationMetadata, PresetCatalogHandle, SlicerContext};
use wasm_bindgen::prelude::*;

use crate::{PresetCatalog, SliceFailure, SliceOutput, parse_overrides};

#[wasm_bindgen(js_name = sliceProjectPlateWithCatalog)]
pub async fn slice_project_plate_with_catalog(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<String>,
    catalog_json: Option<String>,
) -> Result<Vec<u8>, JsValue> {
    let overrides =
        parse_overrides(overrides_json.as_deref()).map_err(|e| JsValue::from_str(&e))?;
    let catalog = catalog_json
        .as_deref()
        .map(PresetCatalogHandle::from_json)
        .transpose()
        .map_err(crate::slice_error_js)?;
    let (collected, mut collect) = crate::warnings::ValidationCollector::new();
    ares_core::slice_project_plate_validated_with_catalog(
        input,
        ares_core::DirectProjectSliceRequest {
            plate,
            overrides: &overrides,
            system_catalog: catalog.as_ref(),
        },
        GenerationMetadata::default(),
        SlicerContext::new(0).with_validation_warning(&mut collect),
    )
    .await
    .map_err(|error| collected.failure(error).js_value())
}

#[wasm_bindgen(js_name = sliceProjectPlateProcessedWithCatalog)]
pub async fn slice_project_plate_processed_with_catalog(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<String>,
    catalog_json: Option<String>,
    cancel: Option<js_sys::SharedArrayBuffer>,
) -> Result<SliceOutput, JsValue> {
    slice_project_plate_processed_with_catalog_failure_bytes_cancel(
        input,
        plate,
        overrides_json.as_deref(),
        catalog_json.as_deref(),
        cancel,
    )
    .await
    .map_err(|error| error.js_value())
}

/// Reuses a loaded `PresetCatalog` handle directly without re-parsing `catalog_json`.
#[wasm_bindgen(js_name = sliceProjectPlateProcessedWithCatalogHandle)]
pub fn slice_project_plate_processed_with_catalog_handle(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<String>,
    catalog: &PresetCatalog,
    cancel: Option<js_sys::SharedArrayBuffer>,
) -> Result<SliceOutput, JsValue> {
    let (collected, mut collect) = crate::warnings::ValidationCollector::new();
    crate::poll_ready(slice_project_plate_processed_with_handle(
        &input,
        plate,
        overrides_json.as_deref(),
        Some(&catalog.handle),
        (
            crate::status::with_cancel(
                SlicerContext::new(0).with_validation_warning(&mut collect),
                cancel,
            ),
            &collected,
        ),
    ))
    .map_err(SliceFailure::from)
    .and_then(|res| res)
    .map_err(|error| error.js_value())
}

pub async fn slice_project_plate_processed_with_catalog_bytes(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<&str>,
    catalog_json: Option<&str>,
) -> Result<SliceOutput, String> {
    slice_project_plate_processed_with_catalog_failure_bytes(
        input,
        plate,
        overrides_json,
        catalog_json,
    )
    .await
    .map_err(|failure| failure.message)
}

/// Same as `slice_project_plate_processed_with_catalog_bytes`, keeping the
/// validation link target and warnings collected before the error.
pub async fn slice_project_plate_processed_with_catalog_failure_bytes(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<&str>,
    catalog_json: Option<&str>,
) -> Result<SliceOutput, SliceFailure> {
    slice_project_plate_processed_with_catalog_failure_bytes_cancel(
        input,
        plate,
        overrides_json,
        catalog_json,
        None,
    )
    .await
}

async fn slice_project_plate_processed_with_catalog_failure_bytes_cancel(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<&str>,
    catalog_json: Option<&str>,
    cancel: Option<js_sys::SharedArrayBuffer>,
) -> Result<SliceOutput, SliceFailure> {
    let catalog = catalog_json
        .map(PresetCatalogHandle::from_json)
        .transpose()
        .map_err(SliceFailure::from)?;
    let (collected, mut collect) = crate::warnings::ValidationCollector::new();
    slice_project_plate_processed_with_handle(
        &input,
        plate,
        overrides_json,
        catalog.as_ref(),
        (
            crate::status::with_cancel(
                SlicerContext::new(0).with_validation_warning(&mut collect),
                cancel,
            ),
            &collected,
        ),
    )
    .await
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = GCodePlugin)]
pub struct GCodePlugin(ares_core::plugin::PluginCapability);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_class = GCodePlugin)]
impl GCodePlugin {
    #[wasm_bindgen(constructor)]
    pub fn new(module_bytes: &[u8], declaration_json: &str) -> Result<Self, JsValue> {
        use ares_plugin_host::{PluginDeclaration, load_gcode_plugin};

        PluginDeclaration::from_json(declaration_json.as_bytes())
            .and_then(|declaration| load_gcode_plugin(module_bytes, declaration))
            .map(Self)
            .map_err(|error| js_sys::Error::new(&error.to_string()).into())
    }

    #[wasm_bindgen(js_name = fromJavaScript)]
    pub fn from_javascript(
        runner: &[u8],
        source: &str,
        declaration_json: &str,
    ) -> Result<Self, JsValue> {
        ares_plugin_host::load_js_plugin(runner, source, declaration_json.as_bytes())
            .map(Self)
            .map_err(|error| js_sys::Error::new(&error.to_string()).into())
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = sliceProjectPlateProcessedWithPlugin)]
pub fn slice_project_plate_processed_with_plugin(
    input: &[u8],
    plate: Option<u32>,
    overrides_json: Option<String>,
    plugin: GCodePlugin,
) -> Result<SliceOutput, JsValue> {
    slice_with_plugin(input, plate, overrides_json.as_deref(), plugin, None)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = sliceProjectPlateProcessedWithCatalogAndPlugin)]
pub fn slice_project_plate_processed_with_catalog_and_plugin(
    input: &[u8],
    plate: Option<u32>,
    overrides_json: Option<String>,
    plugin: GCodePlugin,
    catalog: &PresetCatalog,
) -> Result<SliceOutput, JsValue> {
    slice_with_plugin(
        input,
        plate,
        overrides_json.as_deref(),
        plugin,
        Some(&catalog.handle),
    )
}

#[cfg(target_arch = "wasm32")]
fn slice_with_plugin(
    input: &[u8],
    plate: Option<u32>,
    overrides_json: Option<&str>,
    plugin: GCodePlugin,
    catalog: Option<&PresetCatalogHandle>,
) -> Result<SliceOutput, JsValue> {
    let mut session = ares_core::plugin::PluginSliceSession::new(vec![plugin.0]);
    let (collected, mut collect) = crate::warnings::ValidationCollector::new();
    crate::poll_ready(slice_project_plate_processed_with_handle(
        input,
        plate,
        overrides_json,
        catalog,
        (
            SlicerContext::new(0)
                .with_plugin_session(&mut session)
                .with_validation_warning(&mut collect),
            &collected,
        ),
    ))
    .map_err(SliceFailure::from)
    .and_then(|result| result)
    .map_err(|error| error.js_value())
}

async fn slice_project_plate_processed_with_handle(
    input: &[u8],
    plate: Option<u32>,
    overrides_json: Option<&str>,
    catalog: Option<&PresetCatalogHandle>,
    (context, collected): (SlicerContext<'_>, &crate::warnings::ValidationCollector),
) -> Result<SliceOutput, SliceFailure> {
    let overrides = parse_overrides(overrides_json).map_err(SliceFailure::from)?;
    let (output, custom_gcodes) =
        ares_core::slice_project_plate_processed_validated_with_custom_gcodes(
            input,
            ares_core::DirectProjectSliceRequest {
                plate,
                overrides: &overrides,
                system_catalog: catalog,
            },
            GenerationMetadata::default(),
            context,
        )
        .await
        .map_err(|error| collected.failure(error))?;
    Ok(SliceOutput::from_processed(output).with_custom_gcodes(&custom_gcodes))
}
