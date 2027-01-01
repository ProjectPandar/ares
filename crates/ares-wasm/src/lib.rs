mod actual_speed_profile;
mod all_plates_stats;
mod bed_shape;
mod center_of_mass;
mod colors;
mod config_rules;
mod custom_gcode_overview;
mod direct_project;
mod estimation;
mod filament_legend;
mod heights_widths;
mod layer_colors;
mod model_file;
mod moves;
mod option_scopes;
mod panic_hook;
#[cfg(feature = "panic-probe")]
mod panic_probe;
mod plater;
mod profiles;
mod raw_moves;
#[cfg(target_arch = "wasm32")]
mod resident_project;
mod role_times;
mod scene;
mod search;
mod simplify;
mod status;
mod step_data;
mod step_scene;
mod texture_import;
mod toolpaths_obj;
mod warnings;
mod zip_archive;

pub use all_plates_stats::all_plates_stats;
pub use bed_shape::BedShapeSession;
pub use center_of_mass::CenterOfMassBuffers;
pub use colors::{option_colors, role_colors, view_types};
pub use config_rules::config_rules_text;
pub use direct_project::{
    slice_project_plate_processed_with_catalog, slice_project_plate_processed_with_catalog_bytes,
    slice_project_plate_processed_with_catalog_failure_bytes,
    slice_project_plate_processed_with_catalog_handle, slice_project_plate_with_catalog,
};
pub use moves::{SliceOutput, VertexBuffers, option_types};
pub use option_scopes::option_scopes;
pub use plater::{
    CenterOfMassPrepareData, PlaterClipboard, PlaterSession, PlaterSnapshot, choose_nozzle_count,
    create_plater_session_empty_with_profiles, create_plater_session_from_model_file_with_profiles,
    create_plater_session_from_model_files, create_plater_session_from_model_files_with_profiles,
    create_plater_session_from_step, create_plater_session_from_step_with_profiles,
    create_plater_session_from_stl_files, create_plater_session_from_stl_files_with_profiles,
    create_plater_session_with_profiles, create_temperature_calibration_session, import_three_mf,
    import_three_mf_with_catalog, printer_nozzle_count, printer_purge_mode,
    process_extruder_switch, recalculate_flushing_volumes,
};
pub use raw_moves::MoveBuffers;
pub use warnings::SliceFailure;
pub use zip_archive::{ZipArchiveHandle, open_zip_archive_wasm};

use ares_core::{SliceError, SliceOptions};
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm-threads")]
pub use wasm_bindgen_rayon::init_thread_pool;

/// Prototype-only deterministic panic on a Rayon pool worker.
#[cfg(all(target_arch = "wasm32", feature = "wasm-threads"))]
#[wasm_bindgen(js_name = protoPanicInPoolThread)]
pub fn proto_panic_in_pool_thread() {
    rayon::spawn(|| panic!("pool thread panic"));
}

#[cfg(all(target_arch = "wasm32", feature = "wasm-allocator"))]
#[global_allocator]
static GLOBAL_ALLOCATOR: orx_parallel_wasm_allocator::WasmParallelAllocator<64> =
    orx_parallel_wasm_allocator::WasmParallelAllocator::<64>::new();

pub use model_file::{
    GeometryFileBatch, ModelFileBatch, ModelFileHandle, PreparedGeometry,
    read_model_file_geometry_wasm, read_model_file_wasm, read_step_geometry_wasm,
    read_three_mf_geometry_wasm,
};
pub use profiles::{
    PresetCatalog, filter_compatible_presets_json, guide_models, guide_models_json,
    parse_preset_bundle, parse_preset_bundle_json, placement_scene, profile_settings,
    resolve_default_bed_type, slice_with_profiles_bytes, slice_with_profiles_processed,
};
pub use scene::{SceneData, load_scene, scene_from_bytes, scene_from_bytes_named};
pub use search::{search_settings, search_settings_text};
pub use simplify::{SimplifiedMeshData, simplify_mesh};
pub use step_scene::load_step_scene;
pub use texture_import::{TextureImportHandle, load_texture_import};

/// Preview facet count for a STEP CAD file (`Step::get_triangle_num`).
#[wasm_bindgen(js_name = cadTriangleCount)]
pub fn cad_triangle_count(
    input: Vec<u8>,
    linear_deflection: Option<f64>,
    angle_deflection: Option<f64>,
) -> Result<usize, JsValue> {
    cad_triangle_count_bytes(&input, linear_deflection, angle_deflection).map_err(slice_error_js)
}

pub fn cad_triangle_count_bytes(
    input: &[u8],
    linear_deflection: Option<f64>,
    angle_deflection: Option<f64>,
) -> Result<usize, SliceError> {
    let defaults = ares_core::CadImportOptions::default();
    let options = ares_core::CadImportOptions {
        linear_deflection: linear_deflection.unwrap_or(defaults.linear_deflection),
        angle_deflection: angle_deflection.unwrap_or(defaults.angle_deflection),
        split_compound: false,
    };
    match ares_core::InputFormat::detect(input) {
        ares_core::InputFormat::Step => ares_core::step_triangle_count(input, options),
        _ => Err(SliceError::InvalidInput(
            "triangle count preview requires STEP input".to_owned(),
        )),
    }
}

#[wasm_bindgen]
pub async fn slice_stl(input: Vec<u8>, options_json: String) -> Result<Vec<u8>, JsValue> {
    slice_stl_bytes(input, &options_json)
        .await
        .map_err(|error| JsValue::from_str(&error))
}

pub async fn slice_stl_bytes(input: Vec<u8>, options_json: &str) -> Result<Vec<u8>, String> {
    let options = parse_options(options_json)?;
    ares_core::slice_stl_validated(input, options)
        .await
        .map_err(|error| error.to_string())
}

/// The processed slice of `plate`, with the legend Custom G-code overview of
/// that plate's custom G-codes.
pub async fn slice_project_plate_processed_bytes(
    input: Vec<u8>,
    plate: Option<u32>,
    overrides_json: Option<&str>,
) -> Result<SliceOutput, String> {
    slice_project_plate_processed_with_catalog_bytes(input, plate, overrides_json, None).await
}

/// The print-job `.gcode.3mf` of plate 1 of a saved project: `Plater::send_gcode`
/// (`Plater.cpp:21240`) with the current sliced G-code / CLI `--min-save --slice 1 --export-3mf`.
#[wasm_bindgen(js_name = exportPlateSlicedFile)]
pub async fn export_plate_sliced_file(
    input: Vec<u8>,
    filename: String,
    gcode: Option<Vec<u8>>,
) -> Result<Vec<u8>, JsValue> {
    ares_core::export_saved_sliced_3mf_with_gcode(
        &input,
        &filename,
        true,
        ares_core::SlicerContext::new(0),
        gcode.as_deref(),
    )
    .await
    .map_err(slice_error_js)
}

/// Polls an immediately-ready `ares_core` future without allocating a JS Promise,
/// allowing synchronous `#[wasm_bindgen]` entry points to borrow `&PresetCatalog`.
pub(crate) fn poll_ready<T>(future: impl std::future::Future<Output = T>) -> Result<T, String> {
    let future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match future.poll(&mut cx) {
        std::task::Poll::Ready(value) => Ok(value),
        std::task::Poll::Pending => Err("slicer future yielded unexpectedly".to_owned()),
    }
}

fn slice_error_js(error: SliceError) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// `{key: string|string[]}` → validated `ConfigOverrides` (M854; absent or
/// `undefined` means no overrides).
fn parse_overrides(overrides_json: Option<&str>) -> Result<ares_core::ConfigOverrides, String> {
    match overrides_json {
        None => Ok(ares_core::ConfigOverrides::default()),
        Some(json) => ares_core::ConfigOverrides::from_json(json.as_bytes())
            .map_err(|error| error.to_string()),
    }
}

fn parse_options(options_json: &str) -> Result<SliceOptions, String> {
    serde_json::from_str(options_json).map_err(|error| format!("invalid options JSON: {error}"))
}

/// Serialized `PrintConfigDef` metadata (UTF-8 JSON bytes) for the settings UI.
/// Generated from upstream `PrintConfig.cpp`; see scripts/gen-configdef.mjs.
#[wasm_bindgen(js_name = printConfigDef)]
pub fn print_config_def() -> Vec<u8> {
    ares_core::print_config_def_json().to_vec()
}

/// The OrcaSlicer release whose behaviour the core ports (`ORCA_SLICER_COMPATIBILITY_VERSION`).
#[wasm_bindgen(js_name = orcaSlicerVersion)]
pub fn orca_slicer_version() -> String {
    ares_core::ORCA_SLICER_COMPATIBILITY_VERSION.to_owned()
}

/// `DynamicPrintConfig::get_filament_type` (`PrintConfig.cpp:10696`) display text for slot `id`.
/// `options_json` is the serialized option map with `filament_type`,
/// `filament_is_support` and `filament_id` vectors.
#[wasm_bindgen(js_name = filamentTypeDisplay)]
pub fn filament_type_display(options_json: &str, id: usize) -> Result<String, JsValue> {
    let options = parse_options(options_json).map_err(|error| JsValue::from_str(&error))?;
    options
        .filament_type_display(id)
        .map(|display| display.displayed)
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Decodes a `ConfigOption::serialize()`-form string (as stored in 3MF /
/// presets) for option `key` into typed JSON text. Nullable `nil` elements
/// decode to `null`. Throws on unknown key or a malformed value.
#[wasm_bindgen(js_name = decodeConfigValue)]
pub fn decode_config_value(key: &str, serialized: &str) -> Result<String, JsValue> {
    ares_core::decode_config_value_by_key(key, serialized)
        .map_err(|error| JsValue::from_str(&error))
}

/// Encodes typed JSON text (the shape `decodeConfigValue` returns) for
/// option `key` into its `ConfigOption::serialize()` string. Throws on unknown
/// key or a value of the wrong shape.
#[wasm_bindgen(js_name = encodeConfigValue)]
pub fn encode_config_value(key: &str, typed_json: &str) -> Result<String, JsValue> {
    ares_core::encode_config_value_by_key(key, typed_json)
        .map_err(|error| JsValue::from_str(&error))
}

#[derive(serde::Deserialize)]
struct BorrowedDecodeEntry<'a>(
    #[serde(borrow)] std::borrow::Cow<'a, str>,
    #[serde(borrow)] std::borrow::Cow<'a, str>,
);

#[derive(serde::Deserialize)]
struct BorrowedEncodeEntry<'a>(
    #[serde(borrow)] std::borrow::Cow<'a, str>,
    #[serde(borrow)] &'a serde_json::value::RawValue,
);

/// Decodes a JSON array of `[key, serialized]` pairs into a JSON array of typed values in one call.
#[wasm_bindgen(js_name = decodeConfigValuesJson)]
pub fn decode_config_values_json(entries_json: &str) -> Result<String, JsValue> {
    decode_config_values_text(entries_json).map_err(|error| JsValue::from_str(&error))
}

pub fn decode_config_values_text(entries_json: &str) -> Result<String, String> {
    let entries: Vec<BorrowedDecodeEntry<'_>> = serde_json::from_str(entries_json)
        .map_err(|error| format!("invalid config decode entries JSON: {error}"))?;
    let mut out = String::with_capacity(entries_json.len().max(2));
    out.push('[');
    for (index, BorrowedDecodeEntry(key, serialized)) in entries.into_iter().enumerate() {
        let decoded =
            ares_core::decode_config_value_by_key(&key, &serialized).map_err(|error| {
                let quoted = serde_json::to_string(&*serialized).expect("string serializes");
                format!("{key} = {quoted}: {error}")
            })?;
        if index > 0 {
            out.push(',');
        }
        out.push_str(&decoded);
    }
    out.push(']');
    Ok(out)
}

/// Encodes a JSON array of `[key, typedValue]` pairs into a JSON array of `serialize()` strings in one call.
#[wasm_bindgen(js_name = encodeConfigValuesJson)]
pub fn encode_config_values_json(entries_json: &str) -> Result<String, JsValue> {
    encode_config_values_text(entries_json).map_err(|error| JsValue::from_str(&error))
}

pub fn encode_config_values_text(entries_json: &str) -> Result<String, String> {
    let entries: Vec<BorrowedEncodeEntry<'_>> = serde_json::from_str(entries_json)
        .map_err(|error| format!("invalid config encode entries JSON: {error}"))?;
    let mut encoded = Vec::with_capacity(entries.len());
    for BorrowedEncodeEntry(key, typed) in entries {
        let raw = typed.get();
        let value = ares_core::encode_config_value_by_key(&key, raw)
            .map_err(|error| format!("{key} = {raw}: {error}"))?;
        encoded.push(value);
    }
    serde_json::to_string(&encoded).map_err(|error| error.to_string())
}
