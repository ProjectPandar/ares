use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use ares_core::plugin::PluginCapability;
use notify::{Event, RecursiveMode, Watcher as _};

use crate::{
    MAX_DECLARATION_BYTES, MAX_MODULE_BYTES, PluginDeclaration, gcode_attachment_revision,
    load_gcode_plugin,
};

/// Admitted revision and raw bytes used to compare a subsequent capture.
pub struct AcceptedGCodeRevision {
    digest: String,
    pair: FilePair,
}

impl AcceptedGCodeRevision {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.digest
    }
}

#[derive(PartialEq)]
struct FilePair {
    module: Vec<u8>,
    declaration: Vec<u8>,
}

/// A configured file pair. The watcher is advisory; each capture reads both files twice.
pub struct WatchedGCodeAttachment {
    module: PathBuf,
    declaration: PathBuf,
    dirty: Arc<AtomicBool>,
    _watcher: notify::RecommendedWatcher,
}

impl WatchedGCodeAttachment {
    pub fn new(module: PathBuf, declaration: PathBuf) -> io::Result<Self> {
        let module_dir = parent_dir(&module)?;
        let declaration_dir = parent_dir(&declaration)?;
        let dirty = Arc::new(AtomicBool::new(true));
        let changed = Arc::clone(&dirty);
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if !matches!(event, Ok(event) if event.kind.is_access()) {
                changed.store(true, Ordering::Relaxed);
            }
        })
        .map_err(io::Error::other)?;
        watcher
            .watch(&module_dir, RecursiveMode::NonRecursive)
            .map_err(io::Error::other)?;
        if declaration_dir != module_dir {
            watcher
                .watch(&declaration_dir, RecursiveMode::NonRecursive)
                .map_err(io::Error::other)?;
        }
        Ok(Self {
            module,
            declaration,
            dirty,
            _watcher: watcher,
        })
    }

    /// Returns a newly compiled attachment, or None if the accepted bytes are unchanged.
    /// A read or admission failure never replaces the accepted revision.
    pub fn capture(
        &self,
        accepted: Option<&AcceptedGCodeRevision>,
    ) -> io::Result<Option<(AcceptedGCodeRevision, PluginCapability)>> {
        let dirty = self.dirty.swap(false, Ordering::Relaxed);
        let pair = self.read_pair()?;
        if pair != self.read_pair()? {
            return Err(io::Error::other(
                "plugin files changed while capturing the pair",
            ));
        }
        if !dirty && accepted.is_some_and(|accepted| accepted.pair == pair) {
            return Ok(None);
        }
        let digest = gcode_attachment_revision(&pair.module, &pair.declaration);
        if accepted.is_some_and(|accepted| accepted.digest == digest) {
            return Ok(None);
        }
        let declaration = PluginDeclaration::from_json(&pair.declaration)
            .map_err(|error| file_error(&self.declaration, io::ErrorKind::InvalidData, error))?;
        let capability = load_gcode_plugin(&pair.module, declaration)
            .map_err(|error| file_error(&self.module, io::ErrorKind::InvalidData, error))?;
        Ok(Some((AcceptedGCodeRevision { digest, pair }, capability)))
    }

    fn read_pair(&self) -> io::Result<FilePair> {
        Ok(FilePair {
            module: read_bounded(&self.module, MAX_MODULE_BYTES)?,
            declaration: read_bounded(&self.declaration, MAX_DECLARATION_BYTES)?,
        })
    }
}

fn parent_dir(path: &Path) -> io::Result<PathBuf> {
    let parent = path.parent().filter(|path| !path.as_os_str().is_empty());
    fs::canonicalize(parent.unwrap_or_else(|| Path::new(".")))
        .map_err(|error| file_error(path, error.kind(), error))
}

fn read_bounded(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut data))
        .map_err(|error| file_error(path, error.kind(), error))?;
    if data.len() > limit {
        return Err(file_error(
            path,
            io::ErrorKind::InvalidData,
            format_args!("file exceeds the {limit}-byte limit"),
        ));
    }
    Ok(data)
}

fn file_error(path: &Path, kind: io::ErrorKind, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(kind, format!("plugin file {}: {error}", path.display()))
}
