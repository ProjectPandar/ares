use std::{
    collections::BTreeSet,
    fmt, fs,
    path::{Path, PathBuf},
};

use ares_core::nlohmann_json::{Error, parse_stream};
use ares_core::{LoadedPresetSources, PresetFileFailure, SliceError, VendorManifest};

const INVALID_ITERATOR_207: &str =
    "[json.exception.invalid_iterator.207] cannot use key() for non-object iterators";

const MODEL_STRING_KEYS: &[&str] = &[
    "name",
    "model_id",
    "nozzle_diameter",
    "family",
    "bed_model",
    "bottom_texture_end_name",
    "use_double_extruder_default_texture",
    "bottom_texture_rect",
    "bottom_texture_rect_longer",
    "middle_texture_rect",
    "image_bed_type",
    "bed_texture",
    "hotend_model",
    "default_materials",
    "not_support_bed_type",
];

#[derive(Debug)]
pub(super) struct VendorLoadError {
    pub reason: String,
    pub clean_directory: Option<PathBuf>,
    pub escapes: bool,
}

impl fmt::Display for VendorLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for VendorLoadError {}

impl VendorLoadError {
    fn new(reason: String) -> Self {
        Self {
            reason,
            clean_directory: None,
            escapes: false,
        }
    }

    fn with_clean(reason: String, root: &Path) -> Self {
        Self {
            reason,
            clean_directory: Some(root.to_path_buf()),
            escapes: false,
        }
    }

    fn escaping(reason: String) -> Self {
        Self {
            reason,
            clean_directory: None,
            escapes: true,
        }
    }

    pub(super) fn formatted(&self) -> String {
        let mut message = self.reason.clone();
        if let Some(clean) = self.clean_directory.as_deref() {
            message.push_str(&format!(
                "\nSuggest cleaning the directory {} first",
                clean.display()
            ));
        }
        message
    }
}

pub(super) fn exists(root: &Path, id: &str) -> bool {
    root.join(format!("{id}.json")).is_file() || root.join(format!("{id}.opc")).is_file()
}

pub(super) fn add_vendor(
    sources: &mut LoadedPresetSources,
    loaded: &mut BTreeSet<PathBuf>,
    root: &Path,
    id: &str,
) -> Result<usize, VendorLoadError> {
    let json_path = root.join(format!("{id}.json"));
    if json_path.is_file() {
        if !loaded.insert(json_path.clone()) {
            return Ok(0);
        }
        let bytes = fs::read(&json_path).map_err(|_| {
            VendorLoadError::new(format!(
                "Failed loading configuration file {}",
                json_path.display()
            ))
        })?;
        if serde_json::from_slice::<serde::de::IgnoredAny>(&bytes).is_err()
            && let Err(error) = parse_stream(&bytes)
        {
            return Err(parse_error_101(&json_path, &error, root));
        }
        let manifest = VendorManifest::parse(id, &bytes).map_err(|error| match error {
            SliceError::VendorVersionInvalid { vendor, version } => VendorLoadError::with_clean(
                format!("Vendor {vendor}'s config version: {version} invalid"),
                root,
            ),
            SliceError::InvalidPresetFile(PresetFileFailure::Message(message))
                if message.starts_with("[json.exception.") =>
            {
                VendorLoadError::escaping(message)
            }
            SliceError::InvalidInput(message) => VendorLoadError::with_clean(
                format!(
                    "Failed loading configuration file {}: {message}",
                    json_path.display()
                ),
                root,
            ),
            other => VendorLoadError::with_clean(
                format!(
                    "Failed loading configuration file {}: {other}",
                    json_path.display()
                ),
                root,
            ),
        })?;
        let error_count = manifest.error_count();
        let vendor_dir = root.join(id);
        let mut files = Vec::new();
        // PresetBundle.cpp:8292-8398 parses machine_model_list before preset subfiles.
        for sub_path in manifest.machine_model_sub_paths() {
            let path = vendor_dir.join(sub_path);
            let (bytes, identity) = super::read_file_with_identity(&path).map_err(|_| {
                VendorLoadError::with_clean(
                    format!(
                        "Failed loading configuration file {}: [json.exception.parse_error.101] parse error at line 1, column 1: syntax error while parsing value - unexpected end of input; expected '[', '{{', or a literal",
                        path.display()
                    ),
                    root,
                )
            })?;
            validate_model_subfile(&path, &bytes, root)?;
            files.push((sub_path.to_owned(), bytes, identity));
        }
        // PresetBundle.cpp:8425-8575 parses process, filament, then machine subfiles.
        for sub_path in manifest.preset_sub_paths() {
            let path = vendor_dir.join(sub_path);
            let (bytes, identity) =
                super::read_file_with_identity(&path).map_err(|_| failed_loading(&path, root))?;
            validate_preset_subfile(&path, &bytes, root)?;
            files.push((sub_path.to_owned(), bytes, identity));
        }
        sources
            .add_vendor_manifest(
                manifest,
                files.iter().map(|(sub_path, bytes, identity)| {
                    (sub_path.as_str(), bytes.as_slice(), identity.clone())
                }),
            )
            .map_err(|error| VendorLoadError::with_clean(format!("{error}"), root))?;
        return Ok(error_count);
    }
    let opc_path = root.join(format!("{id}.opc"));
    if opc_path.is_file() {
        if !loaded.insert(opc_path.clone()) {
            return Ok(0);
        }
        let (bytes, identity) = super::read_file_with_identity(&opc_path).map_err(|_| {
            VendorLoadError::new(format!(
                "Failed loading configuration file {}",
                opc_path.display()
            ))
        })?;
        let _ = sources.add_vendor_cache(id, &bytes, identity);
    }
    Ok(0)
}

fn parse_error_101(path: &Path, error: &Error, root: &Path) -> VendorLoadError {
    VendorLoadError::with_clean(
        format!(
            "Failed loading configuration file {}: {error}",
            path.display()
        ),
        root,
    )
}

fn failed_loading(path: &Path, root: &Path) -> VendorLoadError {
    VendorLoadError::with_clean(
        format!("Failed loading configuration file {}", path.display()),
        root,
    )
}

fn validate_model_subfile(path: &Path, bytes: &[u8], root: &Path) -> Result<(), VendorLoadError> {
    let value: serde_json::Value = match serde_json::from_slice(bytes) {
        Ok(value) => value,
        Err(_) => {
            let parsed =
                parse_stream(bytes).map_err(|error| parse_error_101(path, &error, root))?;
            ares_core::nlohmann_json::serde_value(&parsed)
        }
    };
    if value.is_null() || matches!(&value, serde_json::Value::Array(items) if items.is_empty()) {
        return Ok(());
    }
    let Some(fields) = value.as_object() else {
        return Err(VendorLoadError::escaping(INVALID_ITERATOR_207.to_owned()));
    };
    for (key, field_value) in fields {
        if MODEL_STRING_KEYS
            .iter()
            .any(|expected| key.eq_ignore_ascii_case(expected))
            && !field_value.is_string()
        {
            return Err(VendorLoadError::escaping(format!(
                "[json.exception.type_error.302] type must be string, but is {}",
                serde_json_type_name(field_value)
            )));
        }
    }
    Ok(())
}

fn serde_json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

fn validate_preset_subfile(path: &Path, bytes: &[u8], root: &Path) -> Result<(), VendorLoadError> {
    let text = std::str::from_utf8(bytes).map_err(|_| failed_loading(path, root))?;
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => {
            let parsed = parse_stream(bytes).map_err(|_| failed_loading(path, root))?;
            ares_core::nlohmann_json::serde_value(&parsed)
        }
    };
    let Some(fields) = value.as_object() else {
        return Err(failed_loading(path, root));
    };
    if let Some((_, inherits)) = fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("inherits"))
        && !matches!(inherits, serde_json::Value::String(value) if !value.is_empty())
    {
        return Err(failed_loading(path, root));
    }
    ares_core::sanitize_preset_document(text).map_err(|_| failed_loading(path, root))?;
    Ok(())
}

pub(super) fn escaping_failure(error: VendorLoadError, label: &str) -> SliceError {
    SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
        "operator(): can not resolve preset {label}: {}",
        error.reason
    )))
}

pub(super) fn cumulative_failure(errors: &str, label: &str) -> SliceError {
    SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
        "operator(): can not resolve preset {label}: Failed to load presets for inheritance resolution: {errors}"
    )))
}

pub(super) fn error_count_failure(count: usize, label: &str) -> SliceError {
    SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
        "operator(): can not resolve preset {label}: Failed to load presets for inheritance resolution: Preset loading reported {count} error(s)"
    )))
}

pub(super) fn system_failure(error: VendorLoadError, label: &str) -> SliceError {
    let body = if error.escapes {
        error.reason
    } else {
        error.formatted()
    };
    system_message(&body, label)
}

pub(super) fn system_message(reason: &str, label: &str) -> SliceError {
    SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
        "operator(): can not resolve preset {label}: {reason}"
    )))
}

pub(super) fn has_type_and_inherits(json: &str) -> bool {
    let value: serde_json::Value = match serde_json::from_str(json) {
        Ok(value) => value,
        Err(_) => match parse_stream(json.as_bytes()) {
            Ok(parsed) => ares_core::nlohmann_json::serde_value(&parsed),
            Err(_) => return false,
        },
    };
    let Some(fields) = value.as_object() else {
        return false;
    };
    ["type", "inherits"].into_iter().all(|key| {
        fields
            .get(key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| !value.is_empty())
    })
}
