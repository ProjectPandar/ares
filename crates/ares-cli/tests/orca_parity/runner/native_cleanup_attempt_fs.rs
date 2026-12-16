use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) type MirrorMap = BTreeMap<OsString, MirrorEntry>;

pub(super) enum MirrorEntry {
    Replace,
    Link,
    Mixed(MirrorMap),
}

pub(super) fn mirror_dir(
    canonical: &Path,
    sandbox: &Path,
    mutable: &[PathBuf],
    prefix: &Path,
    excluded: Option<&Path>,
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
        if excluded.is_some_and(|path| source.starts_with(path)) {
            continue;
        }
        let target = sandbox.join(&name);
        let mutable_here = mutable.iter().any(|path| path == &relative);
        let mutable_below = mutable
            .iter()
            .any(|path| path != &relative && path.starts_with(&relative));
        let entry_mirror = if mutable_here {
            copy_baseline(&source, &target, excluded)?;
            MirrorEntry::Replace
        } else if mutable_below && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            MirrorEntry::Mixed(mirror_dir(&source, &target, mutable, &relative, excluded)?)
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
            MirrorEntry::Replace => {
                if fs::symlink_metadata(&sandbox).is_ok() {
                    replace_with_sandbox(&sandbox, &canonical)?;
                } else {
                    remove_path(&canonical)?;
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
            MirrorEntry::Mixed(children) => {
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

fn replace_with_sandbox(sandbox: &Path, canonical: &Path) -> Result<(), String> {
    remove_path(canonical)?;
    if let Some(parent) = canonical.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create canonical parent {parent:?}: {error}"))?;
    }
    move_path(sandbox, canonical)
}

pub(super) fn mirror_escaping_inputs(
    args: &[OsString],
    consumed: &HashSet<usize>,
    source_cwd: &Path,
    sandbox_cwd: &Path,
    root: &Path,
) -> Result<(), String> {
    for (index, arg) in args.iter().enumerate() {
        if consumed.contains(&index) {
            continue;
        }
        let text = arg.to_string_lossy();
        if text.starts_with('-') || text.is_empty() {
            continue;
        }
        for piece in text.split(';') {
            if piece.is_empty() || Path::new(piece).is_absolute() {
                continue;
            }
            let canonical = normalize_lexical(&source_cwd.join(piece));
            if canonical.starts_with(source_cwd) {
                continue;
            }
            if fs::symlink_metadata(&canonical).is_err() {
                continue;
            }
            let link = normalize_lexical(&sandbox_cwd.join(piece));
            if !link.starts_with(root) {
                return Err(format!("relative input {piece:?} escapes attempt sandbox"));
            }
            if fs::symlink_metadata(&link).is_ok() {
                continue;
            }
            if let Some(parent) = link.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("create input mirror parent {parent:?}: {error}"))?;
            }
            link_read_only(&canonical, &link)?;
        }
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
            copy_baseline(&entry.path(), &target.join(entry.file_name()), excluded)?;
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
