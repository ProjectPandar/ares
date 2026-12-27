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
