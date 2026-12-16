use std::{fs, path::Path};

use super::fs_helpers::{files_equal, move_path, remove_path, replace_with_sandbox};

pub(super) fn promote_redirected(
    canonical: &Path,
    sandbox: &Path,
    excluded: Option<&Path>,
) -> Result<(), String> {
    let sandbox_meta = match fs::symlink_metadata(sandbox) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if excluded.is_some_and(|artifact| artifact.starts_with(canonical)) {
                return Ok(());
            }
            return remove_path(canonical);
        }
        Err(error) => return Err(format!("inspect output sandbox {sandbox:?}: {error}")),
    };
    let canonical_meta = match fs::symlink_metadata(canonical) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("inspect canonical output {canonical:?}: {error}")),
    };
    if let Some(metadata) = canonical_meta {
        if sandbox_meta.is_dir() && metadata.is_dir() {
            return promote_redirected_dir(canonical, sandbox, excluded);
        }
        if sandbox_meta.is_file() && metadata.is_file() && files_equal(sandbox, canonical)? {
            return Ok(());
        }
    }
    if let Some(artifact) =
        excluded.filter(|artifact| artifact.starts_with(canonical) && *artifact != canonical)
    {
        return replace_with_preserved_artifact(sandbox, canonical, artifact);
    }
    replace_with_sandbox(sandbox, canonical)
}

fn promote_redirected_dir(
    canonical_dir: &Path,
    sandbox_dir: &Path,
    excluded: Option<&Path>,
) -> Result<(), String> {
    let entries = fs::read_dir(canonical_dir)
        .map_err(|error| format!("read canonical output {canonical_dir:?}: {error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!("read canonical output entry in {canonical_dir:?}: {error}")
        })?;
        let canonical = entry.path();
        if excluded.is_some_and(|artifact| canonical.starts_with(artifact)) {
            continue;
        }
        let sandbox = sandbox_dir.join(entry.file_name());
        match fs::symlink_metadata(&sandbox) {
            Ok(_) => promote_redirected(&canonical, &sandbox, excluded)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if excluded.is_some_and(|artifact| artifact.starts_with(&canonical)) {
                    continue;
                }
                remove_path(&canonical)?;
            }
            Err(error) => {
                return Err(format!("inspect output sandbox {sandbox:?}: {error}"));
            }
        }
    }
    let entries = fs::read_dir(sandbox_dir)
        .map_err(|error| format!("read output sandbox {sandbox_dir:?}: {error}"))?;
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("read output sandbox entry in {sandbox_dir:?}: {error}"))?;
        let canonical = canonical_dir.join(entry.file_name());
        if fs::symlink_metadata(&canonical).is_ok() {
            continue;
        }
        replace_with_sandbox(&entry.path(), &canonical)?;
    }
    Ok(())
}

fn replace_with_preserved_artifact(
    sandbox: &Path,
    canonical: &Path,
    artifact: &Path,
) -> Result<(), String> {
    let parent = canonical
        .parent()
        .ok_or_else(|| format!("canonical output {canonical:?} has no parent"))?;
    let relative_artifact = artifact
        .strip_prefix(canonical)
        .map_err(|error| format!("artifact {artifact:?} outside {canonical:?}: {error}"))?;
    let relative_sandbox = sandbox
        .strip_prefix(artifact)
        .map_err(|error| format!("sandbox {sandbox:?} outside artifact {artifact:?}: {error}"))?;
    let holding = tempfile::Builder::new()
        .prefix(".materialize-artifact-")
        .tempdir_in(parent)
        .map_err(|error| format!("create artifact holding directory in {parent:?}: {error}"))?
        .keep();
    let preserved_artifact = holding.join("artifact");
    fs::rename(artifact, &preserved_artifact)
        .map_err(|error| format!("preserve artifact {artifact:?}: {error}"))?;
    let preserved_sandbox = preserved_artifact.join(relative_sandbox);
    let result = (|| -> Result<(), String> {
        remove_path(canonical)?;
        move_path(&preserved_sandbox, canonical)?;
        let restored = canonical.join(relative_artifact);
        if let Some(parent) = restored.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("restore artifact parent {parent:?}: {error}"))?;
        }
        fs::rename(&preserved_artifact, &restored)
            .map_err(|error| format!("restore artifact {restored:?}: {error}"))?;
        Ok(())
    })();
    if result.is_ok() {
        let _ = fs::remove_dir(&holding);
    }
    result
}
