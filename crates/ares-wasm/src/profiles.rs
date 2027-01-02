mod catalog;

use crate::SliceFailure;
use ares_core::{GenerationMetadata, ProfileSliceRequest, SlicerContext};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

pub use catalog::PresetCatalog;

#[wasm_bindgen(js_name = resolveDefaultBedType)]
pub fn resolve_default_bed_type(hint: String, model_id: &str) -> String {
    ares_core::DefaultBedType(hint)
        .resolve(model_id)
        .as_str()
        .to_owned()
}

#[wasm_bindgen(js_name = parsePresetBundle)]
pub fn parse_preset_bundle(input: Vec<u8>, filename: String) -> Result<String, JsValue> {
    parse_preset_bundle_json(&input, &filename).map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen(js_name = parsePresetImport)]
pub fn parse_preset_import(inputs: js_sys::Array, names_json: String) -> Result<String, JsValue> {
    let names: Vec<String> = serde_json::from_str(&names_json)
        .map_err(|error| JsValue::from_str(&format!("invalid import names JSON: {error}")))?;
    if inputs.length() as usize != names.len() {
        return Err(JsValue::from_str("each preset input needs a filename"));
    }
    let bytes: Vec<Vec<u8>> = inputs
        .iter()
        .map(|value| {
            value
                .dyn_into::<js_sys::Uint8Array>()
                .map(|bytes| bytes.to_vec())
                .map_err(|_| JsValue::from_str("preset inputs must be Uint8Array values"))
        })
        .collect::<Result<_, _>>()?;
    let files: Vec<(&str, &[u8])> = names
        .iter()
        .zip(bytes.iter())
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    serde_json::to_string(&ares_core::import_preset_files(&files)).map_err(|error| {
        JsValue::from_str(&format!("preset import result cannot serialize: {error}"))
    })
}

pub fn parse_preset_bundle_json(input: &[u8], filename: &str) -> Result<String, String> {
    let bundle = ares_core::parse_preset_bundle(input, filename).map_err(|e| e.to_string())?;
    serde_json::to_string(&bundle)
        .map_err(|error| format!("preset bundle result cannot serialize: {error}"))
}

/// The setup guide's printer models of vendor envelopes `[{id, index, files}]` holding only
/// `machine_model_list` files, as JSON `[{vendor, model, name, variants, default_materials}]`.
#[wasm_bindgen(js_name = guideModels)]
pub fn guide_models(vendors_json: Vec<u8>) -> Result<String, JsValue> {
    guide_models_json(&vendors_json).map_err(|error| JsValue::from_str(&error))
}

pub fn guide_models_json(vendors_json: &[u8]) -> Result<String, String> {
    let models = ares_core::guide_models(vendors_json).map_err(|error| error.to_string())?;
    serde_json::to_string(&models)
        .map_err(|error| format!("guide models cannot serialize: {error}"))
}

pub fn filter_compatible_presets_json(
    catalog_json: &str,
    printer: &str,
    process: Option<&str>,
) -> Result<String, String> {
    let filtered = ares_core::filter_compatible_presets(catalog_json, printer, process)
        .map_err(|error| error.to_string())?;
    serde_json::to_string(&filtered)
        .map_err(|error| format!("compatible preset result cannot serialize: {error}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProfileSliceOptions {
    pub(crate) plate: Option<u32>,
    pub(crate) seed: u32,
    #[serde(default)]
    pub(crate) render_thumbnails: bool,
    /// M854 user edits in the same `{key: token}` shape as
    /// `sliceProjectPlate`'s `overridesJson`; deserialization validates
    /// every entry (shared with `ConfigOverrides::from_json`).
    #[serde(default)]
    overrides: Option<ares_core::ConfigOverrides>,
    /// Model placement (`--center` transform); "none" by default.
    #[serde(default)]
    placement: Option<String>,
    /// `Print::set_check_multi_filaments_compatibility(!allow)` (`Print.hpp:1360`).
    #[serde(default)]
    pub(crate) allow_mix_temp: bool,
    /// Named preset drafts applied to that preset's resolved config before slots compose.
    #[serde(default)]
    preset_edits: Vec<serde_json::Value>,
    #[serde(skip)]
    parsed_edits: Vec<ares_core::PresetEdit>,
}

impl ProfileSliceOptions {
    pub(crate) fn parse(options_json: &str) -> Result<Self, String> {
        let mut options: ProfileSliceOptions = serde_json::from_str(options_json)
            .map_err(|error| format!("invalid profile slice options JSON: {error}"))?;
        if let Some(placement) = &options.placement {
            ares_core::Placement::parse(placement).map_err(|error| error.to_string())?;
        }
        options.parsed_edits = options.parse_edits()?;
        Ok(options)
    }

    fn parse_edits(&self) -> Result<Vec<ares_core::PresetEdit>, String> {
        self.preset_edits
            .iter()
            .map(|entry| {
                let kind = match entry.get("kind").and_then(|v| v.as_str()) {
                    Some("filament") => ares_core::ProfileKind::Filament,
                    Some("process") => ares_core::ProfileKind::Process,
                    Some("machine") => ares_core::ProfileKind::Machine,
                    other => return Err(format!("invalid preset edit kind: {other:?}")),
                };
                let name = entry
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "preset edit name is required".to_owned())?
                    .to_owned();
                let overrides = entry
                    .get("overrides")
                    .ok_or_else(|| "preset edit overrides are required".to_owned())?;
                let overrides =
                    ares_core::ConfigOverrides::from_json(overrides.to_string().as_bytes())
                        .map_err(|error| error.to_string())?;
                Ok(ares_core::PresetEdit {
                    kind,
                    name,
                    overrides,
                })
            })
            .collect()
    }

    pub(crate) fn overrides(&self) -> ares_core::ConfigOverrides {
        let base = self.overrides.clone().unwrap_or_default();
        if self.parsed_edits.is_empty() {
            base
        } else {
            base.with_preset_edits(self.parsed_edits.clone())
        }
    }

    pub(crate) fn placement(&self) -> ares_core::Placement {
        self.placement
            .as_deref()
            .and_then(|value| ares_core::Placement::parse(value).ok())
            .unwrap_or(ares_core::Placement::None)
    }
}

#[wasm_bindgen(js_name = validateWithProfilesProcessed)]
pub fn validate_with_profiles_processed_wasm(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<String, JsValue> {
    let options =
        ProfileSliceOptions::parse(&options_json).map_err(|error| JsValue::from_str(&error))?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ares_core::ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    let context = SlicerContext::new(options.seed).with_allow_mix_temp(options.allow_mix_temp);
    let result = ares_core::validate_with_profiles_processed(input, request, context);
    Ok(crate::warnings::validation_outcome_json(result))
}

pub async fn slice_with_profiles_bytes(
    input: Vec<u8>,
    filename: &str,
    catalog_json: &str,
    selection_json: &str,
    options_json: &str,
) -> Result<Vec<u8>, String> {
    let options = ProfileSliceOptions::parse(options_json)?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
        filename,
        catalog_json,
        selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    ares_core::slice_with_profiles_validated(
        input,
        request,
        GenerationMetadata::default(),
        SlicerContext::new(options.seed)
            .with_render_thumbnails(options.render_thumbnails)
            .with_allow_mix_temp(options.allow_mix_temp),
    )
    .await
    .map_err(|error| error.to_string())
}

#[wasm_bindgen(js_name = sliceWithProfilesProcessed)]
#[allow(clippy::too_many_arguments)]
pub fn slice_with_profiles_processed(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
    cancel: Option<js_sys::SharedArrayBuffer>,
) -> Result<crate::SliceOutput, JsValue> {
    let (output, custom_gcodes) =
        crate::poll_ready(slice_with_profiles_processed_with_custom_gcodes_bytes(
            input,
            &filename,
            catalog.catalog_json(),
            &selection_json,
            &options_json,
            cancel,
        ))
        .map_err(SliceFailure::from)
        .and_then(|res| res)
        .map_err(|error| error.js_value())?;
    Ok(crate::SliceOutput::from_processed(output).with_custom_gcodes(&custom_gcodes))
}

#[allow(clippy::too_many_arguments)]
async fn slice_with_profiles_processed_with_custom_gcodes_bytes(
    input: Vec<u8>,
    filename: &str,
    catalog_json: &str,
    selection_json: &str,
    options_json: &str,
    cancel: Option<js_sys::SharedArrayBuffer>,
) -> Result<
    (
        ares_core::gcode_processor::ProcessedGCode,
        Vec<ares_core::gcode_processor::CustomGCodeItem>,
    ),
    SliceFailure,
> {
    let options = ProfileSliceOptions::parse(options_json).map_err(SliceFailure::from)?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ares_core::ProfileSliceRequest {
        filename,
        catalog_json,
        selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    let (collected, mut collect) = crate::warnings::ValidationCollector::new();
    ares_core::slice_with_profiles_processed_validated_with_custom_gcodes(
        input,
        request,
        ares_core::GenerationMetadata::default(),
        crate::status::with_cancel(
            SlicerContext::new(options.seed)
                .with_gui_path_conflict_check()
                .with_render_thumbnails(options.render_thumbnails)
                .with_allow_mix_temp(options.allow_mix_temp)
                .with_validation_warning(&mut collect),
            cancel,
        ),
    )
    .await
    .map_err(|error| collected.failure(error))
}

#[wasm_bindgen(js_name = profileSettings)]
pub fn profile_settings(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<String, JsValue> {
    crate::poll_ready(profile_settings_json(
        input,
        &filename,
        catalog.catalog_json(),
        &selection_json,
        &options_json,
    ))
    .and_then(|res| res)
    .map_err(|error| JsValue::from_str(&error))
}

pub async fn profile_settings_json(
    input: Vec<u8>,
    filename: &str,
    catalog_json: &str,
    selection_json: &str,
    options_json: &str,
) -> Result<String, String> {
    let options = ProfileSliceOptions::parse(options_json)?;
    let overrides = options.overrides();
    let settings = ares_core::profile_settings(
        input,
        ares_core::GuiProfileSliceRequest(ares_core::ProfileSliceRequest {
            filename,
            catalog_json,
            selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        }),
    )
    .await
    .map_err(|error| error.to_string())?;
    serde_json::to_string(&settings)
        .map_err(|error| format!("profile settings cannot serialize: {error}"))
}

/// Returns the placed scene (after `placement` is applied) as `SceneData`,
/// reusing the existing scene extraction. Bed shape (`printable_area`) is
/// available in the metadata's `settings.printer` section.
#[wasm_bindgen(js_name = placementScene)]
pub fn placement_scene(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<crate::SceneData, JsValue> {
    let options =
        ProfileSliceOptions::parse(&options_json).map_err(|error| JsValue::from_str(&error))?;
    let overrides = options.overrides();
    let project = crate::poll_ready(ares_core::profile_placed_project(
        input,
        ares_core::GuiProfileSliceRequest(ares_core::ProfileSliceRequest {
            filename: &filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        }),
    ))
    .map_err(|error| JsValue::from_str(&error))?
    .map_err(|error| JsValue::from_str(&error.to_string()))?;
    crate::scene::project_scene_data(&project)
        .map_err(|error| JsValue::from_str(&error.to_string()))
}
