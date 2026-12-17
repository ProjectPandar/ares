use std::{
    collections::{BTreeMap, HashSet},
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub(super) type MirrorMap = BTreeMap<OsString, MirrorEntry>;

pub(super) enum MirrorEntry {
    Copy,
    Link,
    Dir(MirrorMap),
}

pub(super) struct MirrorContext<'a> {
    pub(super) mutable: &'a [PathBuf],
    pub(super) read_only_inputs: &'a HashSet<PathBuf>,
    pub(super) excluded: Option<&'a Path>,
}

fn is_cache_trace(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.starts_with("cache-command-"))
}

fn is_attempt_tree(path: &Path) -> bool {
    if path.file_name() != Some(OsStr::new("attempts")) {
        return false;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry.file_name().to_str().is_some_and(|name| {
            name.strip_prefix("attempt-").is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
            })
        })
    })
}

pub(super) fn mirror_dir(
    canonical: &Path,
    sandbox: &Path,
    prefix: &Path,
    context: &MirrorContext<'_>,
) -> Result<MirrorMap, String> {
    fs::create_dir_all(sandbox)
        .map_err(|error| format!("create sandbox directory {sandbox:?}: {error}"))?;
    let entries = match fs::read_dir(canonical) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(MirrorMap::new()),
        Err(error) => return Err(format!("read canonical directory {canonical:?}: {error}")),
    };
    let mut entries = entries
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("read canonical directory {canonical:?}: {error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    let mut mirror = MirrorMap::new();
    for entry in entries {
        let name = entry.file_name();
        let relative = prefix.join(&name);
        let source = entry.path();
        if is_cache_trace(&name) {
            continue;
        }
        let kind = entry
            .file_type()
            .map_err(|error| format!("inspect baseline entry {source:?}: {error}"))?;
        if kind.is_dir() && is_attempt_tree(&source) {
            continue;
        }
        if context
            .excluded
            .is_some_and(|path| source.starts_with(path))
        {
            continue;
        }
        let target = sandbox.join(&name);
        let is_mutable = context.mutable.iter().any(|path| {
            path.as_os_str().is_empty() || path == &relative || relative.starts_with(path)
        });
        let entry_mirror = if kind.is_dir() {
            MirrorEntry::Dir(mirror_dir(&source, &target, &relative, context)?)
        } else if kind.is_file() && !is_mutable && context.read_only_inputs.contains(&relative) {
            link_read_only(&source, &target)?;
            MirrorEntry::Link
        } else if kind.is_file() {
            copy_baseline(&source, &target, context.excluded)?;
            MirrorEntry::Copy
        } else {
            link_read_only(&source, &target)?;
            MirrorEntry::Link
        };
        mirror.insert(name, entry_mirror);
    }
    Ok(mirror)
}

pub(super) fn promote_cwd(
    canonical: &Path,
    sandbox: &Path,
    mirror: &MirrorMap,
) -> Result<(), String> {
    fs::create_dir_all(canonical)
        .map_err(|error| format!("create canonical cwd {canonical:?}: {error}"))?;
    promote_dir(canonical, sandbox, mirror)
}

fn promote_dir(canonical_dir: &Path, sandbox_dir: &Path, mirror: &MirrorMap) -> Result<(), String> {
    for (name, entry) in mirror {
        let canonical = canonical_dir.join(name);
        let sandbox = sandbox_dir.join(name);
        match entry {
            MirrorEntry::Copy => {
                let metadata = match fs::symlink_metadata(&sandbox) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        remove_path(&canonical)?;
                        continue;
                    }
                    Err(error) => {
                        return Err(format!("inspect sandbox entry {sandbox:?}: {error}"));
                    }
                };
                let unchanged = metadata.file_type().is_file()
                    && fs::symlink_metadata(&canonical).is_ok_and(|meta| meta.is_file())
                    && files_equal(&sandbox, &canonical)?;
                if !unchanged {
                    replace_with_sandbox(&sandbox, &canonical)?;
                }
            }
            MirrorEntry::Link => {
                let metadata = match fs::symlink_metadata(&sandbox) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        remove_path(&canonical)?;
                        continue;
                    }
                    Err(error) => {
                        return Err(format!("inspect sandbox entry {sandbox:?}: {error}"));
                    }
                };
                let linked = metadata.file_type().is_symlink()
                    && fs::read_link(&sandbox)
                        .map_err(|error| format!("read sandbox link {sandbox:?}: {error}"))?
                        == canonical;
                if !linked {
                    replace_with_sandbox(&sandbox, &canonical)?;
                }
            }
            MirrorEntry::Dir(children) => {
                let metadata = match fs::symlink_metadata(&sandbox) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        remove_path(&canonical)?;
                        continue;
                    }
                    Err(error) => {
                        return Err(format!("inspect sandbox entry {sandbox:?}: {error}"));
                    }
                };
                if metadata.is_dir()
                    && fs::symlink_metadata(&canonical).is_ok_and(|meta| meta.is_dir())
                {
                    promote_dir(&canonical, &sandbox, children)?;
                } else {
                    replace_with_sandbox(&sandbox, &canonical)?;
                }
            }
        }
    }
    let entries = fs::read_dir(sandbox_dir)
        .map_err(|error| format!("read sandbox cwd {sandbox_dir:?}: {error}"))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("read sandbox cwd entry in {sandbox_dir:?}: {error}"))?;
        let name = entry.file_name();
        if mirror.contains_key(&name) {
            continue;
        }
        replace_with_sandbox(&entry.path(), &canonical_dir.join(name))?;
    }
    Ok(())
}

pub(super) fn replace_with_sandbox(sandbox: &Path, canonical: &Path) -> Result<(), String> {
    remove_path(canonical)?;
    if let Some(parent) = canonical.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create canonical parent {parent:?}: {error}"))?;
    }
    move_path(sandbox, canonical)
}

pub(super) fn files_equal(left: &Path, right: &Path) -> Result<bool, String> {
    let left_meta =
        fs::metadata(left).map_err(|error| format!("inspect baseline file {left:?}: {error}"))?;
    let right_meta = fs::metadata(right)
        .map_err(|error| format!("inspect canonical baseline file {right:?}: {error}"))?;
    if !left_meta.is_file() || !right_meta.is_file() || left_meta.len() != right_meta.len() {
        return Ok(false);
    }
    let mut left_file =
        fs::File::open(left).map_err(|error| format!("open baseline file {left:?}: {error}"))?;
    let mut right_file =
        fs::File::open(right).map_err(|error| format!("open canonical file {right:?}: {error}"))?;
    let mut left_buffer = [0_u8; 16 * 1024];
    let mut right_buffer = [0_u8; 16 * 1024];
    loop {
        let left_read = left_file
            .read(&mut left_buffer)
            .map_err(|error| format!("read baseline file {left:?}: {error}"))?;
        let right_read = right_file
            .read(&mut right_buffer)
            .map_err(|error| format!("read canonical file {right:?}: {error}"))?;
        if left_read != right_read {
            return Ok(false);
        }
        if left_read == 0 {
            return Ok(true);
        }
        if left_buffer[..left_read] != right_buffer[..right_read] {
            return Ok(false);
        }
    }
}

pub(super) fn mirror_escaping_option_inputs(
    pieces: &[String],
    source_cwd: &Path,
    cwd: &Path,
    root: &Path,
    excluded: Option<&Path>,
) -> Result<(), String> {
    for piece in pieces {
        let canonical = normalize_lexical(&source_cwd.join(piece));
        if excluded.is_some_and(|path| canonical.starts_with(path)) {
            continue;
        }
        if fs::symlink_metadata(&canonical).is_err() {
            continue;
        }
        let target = normalize_lexical(&cwd.join(piece));
        if !target.starts_with(root) {
            return Err(format!(
                "relative option value {piece:?} escapes attempt sandbox"
            ));
        }
        if fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create option mirror parent {parent:?}: {error}"))?;
        }
        link_read_only(&canonical, &target)?;
    }
    Ok(())
}

pub(super) fn normalize_lexical(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => result.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if result.file_name().is_some() {
                    result.pop();
                } else if !result.has_root() {
                    result.push("..");
                }
            }
            Component::Normal(part) => result.push(part),
        }
    }
    result
}

pub(super) fn copy_baseline(
    source: &Path,
    target: &Path,
    excluded: Option<&Path>,
) -> Result<(), String> {
    if is_attempt_tree(source) {
        return Ok(());
    }
    if excluded.is_some_and(|path| source.starts_with(path)) {
        return Ok(());
    }
    let metadata = match fs::metadata(source) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("inspect baseline {source:?}: {error}")),
    };
    if metadata.is_dir() {
        fs::create_dir_all(target)
            .map_err(|error| format!("create baseline directory {target:?}: {error}"))?;
        for entry in fs::read_dir(source)
            .map_err(|error| format!("read baseline directory {source:?}: {error}"))?
        {
            let entry =
                entry.map_err(|error| format!("read baseline entry in {source:?}: {error}"))?;
            let name = entry.file_name();
            if is_cache_trace(&name) || is_attempt_tree(&entry.path()) {
                continue;
            }
            copy_baseline(&entry.path(), &target.join(name), excluded)?;
        }
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create baseline parent {parent:?}: {error}"))?;
        }
        fs::copy(source, target)
            .map_err(|error| format!("copy baseline file {source:?}: {error}"))?;
    }
    Ok(())
}

#[cfg(unix)]
fn link_read_only(source: &Path, target: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(source, target)
        .map_err(|error| format!("link read-only input {source:?} at {target:?}: {error}"))
}

#[cfg(not(unix))]
fn link_read_only(source: &Path, target: &Path) -> Result<(), String> {
    copy_baseline(source, target, None)
}

pub(super) fn remove_path(path: &Path) -> Result<(), String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("inspect path {path:?}: {error}")),
    };
    if metadata.is_dir() {
        fs::remove_dir_all(path).map_err(|error| format!("remove directory {path:?}: {error}"))
    } else {
        fs::remove_file(path).map_err(|error| format!("remove file {path:?}: {error}"))
    }
}

pub(super) fn move_path(source: &Path, target: &Path) -> Result<(), String> {
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            copy_baseline(source, target, None)?;
            remove_path(source)
        }
        Err(error) => Err(format!("move {source:?} to {target:?}: {error}")),
    }
}
