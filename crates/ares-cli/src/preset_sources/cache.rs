use std::{
    cell::RefCell,
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use ares_core::SourceIdentity;

use super::source_identity;

thread_local! {
    /// Preset bytes read during the dispatcher preflight and handed to the action
    /// preset loaders instead of reopening the same file.
    static PRESET_SOURCES: RefCell<HashMap<PathBuf, (String, SourceIdentity)>> =
        RefCell::new(HashMap::new());
    /// Sanitized preset documents reused by later readers of the same file.
    static SANITIZED_PRESETS: RefCell<HashMap<String, CachedSanitized>> =
        RefCell::new(HashMap::new());
}

#[derive(Clone)]
pub(super) struct CachedSanitized {
    pub(super) json: String,
    pub(super) substitutions: Vec<ares_core::ConfigSubstitution>,
    pub(super) invalid_json_types: Vec<String>,
    pub(super) invalid_json_array: Option<String>,
    pub(super) logged: bool,
}

fn log_invalid(
    label: &str,
    invalid_json_types: &[String],
    invalid_json_array: Option<&str>,
    log: &mut crate::diagnostics::DiagnosticLog,
) {
    for key in invalid_json_types {
        log.preset_invalid_json_type(label, key);
    }
    if let Some(key) = invalid_json_array {
        log.preset_invalid_json_array(label, key);
    }
}

pub(super) fn sanitize_cached(
    label: &str,
    json: &str,
    log: Option<&mut crate::diagnostics::DiagnosticLog>,
) -> Result<(String, Vec<ares_core::ConfigSubstitution>), String> {
    if let Some(entry) = SANITIZED_PRESETS.with(|cache| cache.borrow().get(label).cloned()) {
        if !entry.logged
            && let Some(log) = log
        {
            log_invalid(
                label,
                &entry.invalid_json_types,
                entry.invalid_json_array.as_deref(),
                log,
            );
            mark_sanitized_logged(label);
        }
        return Ok((entry.json, entry.substitutions));
    }
    let sanitized = ares_core::sanitize_preset_document(json)?;
    let logged = log.is_some();
    if let Some(log) = log {
        log_invalid(
            label,
            &sanitized.invalid_json_types,
            sanitized.invalid_json_array.as_deref(),
            log,
        );
    }
    let entry = CachedSanitized {
        json: sanitized.json,
        substitutions: sanitized.substitutions,
        invalid_json_types: sanitized.invalid_json_types,
        invalid_json_array: sanitized.invalid_json_array,
        logged,
    };
    SANITIZED_PRESETS.with(|cache| {
        cache.borrow_mut().insert(label.to_owned(), entry.clone());
    });
    Ok((entry.json, entry.substitutions))
}

fn mark_sanitized_logged(label: &str) {
    SANITIZED_PRESETS.with(|cache| {
        if let Some(entry) = cache.borrow_mut().get_mut(label) {
            entry.logged = true;
        }
    });
}

pub(super) fn read_preset_source(path: &Path) -> io::Result<(String, SourceIdentity)> {
    if let Some(cached) = PRESET_SOURCES.with(|sources| sources.borrow().get(path).cloned()) {
        return Ok(cached);
    }
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let identity = source_identity(&file)?;
    let mut json = String::new();
    file.read_to_string(&mut json)?;
    PRESET_SOURCES.with(|sources| {
        sources
            .borrow_mut()
            .insert(path.to_path_buf(), (json.clone(), identity.clone()));
    });
    Ok((json, identity))
}
