use std::{
    collections::BTreeSet,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use ares_core::{LoadedPresetSources, PresetFileFailure, SliceError, VendorManifest};

#[derive(Debug)]
pub(super) struct VendorLoadError {
    pub reason: String,
    pub clean_directory: Option<PathBuf>,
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
        }
    }

    fn with_clean(reason: String, root: &Path) -> Self {
        Self {
            reason,
            clean_directory: Some(root.to_path_buf()),
        }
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
) -> Result<(), VendorLoadError> {
    let json_path = root.join(format!("{id}.json"));
    if json_path.is_file() {
        if !loaded.insert(json_path.clone()) {
            return Ok(());
        }
        let bytes = fs::read(&json_path).map_err(|_| {
            VendorLoadError::new(format!(
                "Failed loading configuration file {}",
                json_path.display()
            ))
        })?;
        if let Err(error) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            return Err(VendorLoadError::with_clean(
                format!(
                    "Failed loading configuration file {}: [json.exception.parse_error.101] parse error at line {}, column {}: {}",
                    json_path.display(),
                    error.line(),
                    error.column(),
                    error
                ),
                root,
            ));
        }
        let manifest = VendorManifest::parse(id, &bytes).map_err(|error| match error {
            SliceError::VendorVersionInvalid { vendor, version } => VendorLoadError::with_clean(
                format!("Vendor {vendor}'s config version: {version} invalid"),
                root,
            ),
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
        let vendor_dir = root.join(id);
        let mut files = Vec::new();
        for sub_path in manifest.sub_paths() {
            let path = vendor_dir.join(sub_path);
            let (bytes, identity) = super::read_file_with_identity(&path)
                .map_err(|error| sub_path_error(&path, &error, root))?;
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
        return Ok(());
    }
    let opc_path = root.join(format!("{id}.opc"));
    if opc_path.is_file() {
        if !loaded.insert(opc_path.clone()) {
            return Ok(());
        }
        let (bytes, identity) = super::read_file_with_identity(&opc_path).map_err(|_| {
            VendorLoadError::new(format!(
                "Failed loading configuration file {}",
                opc_path.display()
            ))
        })?;
        let _ = sources.add_vendor_cache(id, &bytes, identity);
    }
    Ok(())
}

pub(super) fn failure(error: VendorLoadError, label: &str, system: &Path) -> SliceError {
    let clean = error
        .clean_directory
        .as_deref()
        .map_or_else(|| system.to_path_buf(), Path::to_path_buf);
    let mut message = format!(
        "operator(): can not resolve preset {label}: Failed to load presets for inheritance resolution: {}",
        error.reason
    );
    if error.clean_directory.is_some() {
        message.push_str(&format!(
            "\nSuggest cleaning the directory {} first\n",
            clean.display()
        ));
    }
    SliceError::InvalidPresetFile(PresetFileFailure::Message(message))
}

fn sub_path_error(path: &Path, error: &io::Error, root: &Path) -> VendorLoadError {
    let reason = if error.kind() == io::ErrorKind::NotFound {
        format!("Failed loading configuration file {}", path.display())
    } else {
        format!(
            "Failed loading configuration file {}: {error}",
            path.display()
        )
    };
    VendorLoadError::with_clean(reason, root)
}

pub(super) fn system_failure(error: VendorLoadError, label: &str, system: &Path) -> SliceError {
    let clean = error
        .clean_directory
        .as_deref()
        .map_or_else(|| system.to_path_buf(), Path::to_path_buf);
    let mut message = format!(
        "operator(): can not resolve preset {label}: {}",
        error.reason
    );
    if error.clean_directory.is_some() {
        message.push_str(&format!(
            "\nSuggest cleaning the directory {} first",
            clean.display()
        ));
    }
    SliceError::InvalidPresetFile(PresetFileFailure::Message(message))
}

pub(super) fn has_type_and_inherits(json: &str) -> bool {
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(json) else {
        return false;
    };
    ["type", "inherits"].into_iter().all(|key| {
        fields
            .get(key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| !value.is_empty())
    })
}
