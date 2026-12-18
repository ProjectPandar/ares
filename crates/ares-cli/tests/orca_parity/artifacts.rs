//! External byte evidence for Print::export_gcode / GCode::do_export validation.
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(super) const EVIDENCE: &str = "ordered_bytes_generator_only";

#[cfg(test)]
#[path = "artifacts_btt_tests.rs"]
mod btt_tests;

pub(super) fn root_from_env() -> Result<PathBuf, String> {
    let root = std::env::var_os("ARES_PARITY_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .ok_or("set ARES_PARITY_ARTIFACT_ROOT to a caller-selected external directory")?;
    if !root.is_absolute() {
        return Err("ARES_PARITY_ARTIFACT_ROOT must be absolute and external".into());
    }
    let existing = root.ancestors().find(|path| path.exists()).unwrap();
    let canonical = existing.canonicalize().map_err(|e| e.to_string())?;
    let repo = crate::runner::repo_root()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if canonical.starts_with(repo)
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("ARES_PARITY_ARTIFACT_ROOT must be outside the repository".into());
    }
    fs::create_dir_all(&root).map_err(|e| format!("{root:?}: {e}"))?;
    root.canonicalize().map_err(|e| e.to_string())
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{path:?}: {e}"))?;
    file.write_all(bytes).map_err(|e| format!("{path:?}: {e}"))
}

/// Summary outputs are per-run documents: unlike case artifacts they must
/// replace any previous run's file instead of failing on `create_new`.
pub(super) fn overwrite(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|e| format!("{path:?}: {e}"))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("{path:?}: {e}"))
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize]);
        out.push(HEX[(byte & 0x0f) as usize]);
    }
    String::from_utf8(out).unwrap()
}

fn hash_file(file: &mut fs::File) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex(&hasher.finalize()))
}

#[cfg(unix)]
fn executable_sha256(executable: &Path) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;

    let meta = fs::metadata(executable).map_err(|e| e.to_string())?;
    let key = (
        meta.dev(),
        meta.ino(),
        meta.size(),
        meta.mtime(),
        meta.mtime_nsec(),
    );
    let cache_dir = std::env::temp_dir().join("ares-test-exe-sha256");
    let cache_path = cache_dir.join(format!(
        "{}-{}-{}-{}-{}.sha256",
        key.0, key.1, key.2, key.3, key.4
    ));
    if let Ok(cached) = fs::read_to_string(&cache_path)
        && cached.len() == 64
        && cached
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Ok(cached);
    }

    let mut file = fs::File::open(executable).map_err(|e| e.to_string())?;
    let file_meta = file.metadata().map_err(|e| e.to_string())?;
    let digest = hash_file(&mut file)?;
    let file_key = (
        file_meta.dev(),
        file_meta.ino(),
        file_meta.size(),
        file_meta.mtime(),
        file_meta.mtime_nsec(),
    );
    if file_key == key
        && fs::create_dir_all(&cache_dir).is_ok()
        && let Ok(mut tmp) = tempfile::NamedTempFile::new_in(&cache_dir)
        && tmp.write_all(digest.as_bytes()).is_ok()
    {
        let tmp_path = tmp.into_temp_path();
        if fs::rename(&tmp_path, &cache_path).is_ok() {
            let _ = tmp_path.keep();
        }
    }
    Ok(digest)
}

#[cfg(not(unix))]
fn executable_sha256(executable: &Path) -> Result<String, String> {
    let mut file = fs::File::open(executable).map_err(|e| e.to_string())?;
    hash_file(&mut file)
}

fn build_identity() -> Result<Value, String> {
    static IDENTITY: OnceLock<Result<Value, String>> = OnceLock::new();
    IDENTITY
        .get_or_init(|| {
            let executable = std::env::current_exe().map_err(|e| e.to_string())?;
            let digest = executable_sha256(&executable)?;
            Ok(json!({
                "executable": executable,
                "executable_sha256": digest,
                "revision": option_env!("ARES_PARITY_BUILD_REVISION").unwrap_or("unknown"),
                "revision_provenance": if option_env!("ARES_PARITY_BUILD_REVISION").is_some() {
                    "compile_time_environment_claim"
                } else { "unknown" },
                "generation_metadata": "2026-08-27T00:00:00",
            }))
        })
        .clone()
}

pub(super) fn compare(
    root: &Path,
    label: &str,
    project: Result<&[u8], String>,
    reference: Result<&[u8], String>,
    source: Value,
) -> Result<crate::ParityOutcome, String> {
    // Random directories prevent label/path collisions and overwriting prior evidence.
    let directory = tempfile::Builder::new()
        .prefix("case-")
        .tempdir_in(root)
        .map_err(|e| format!("{root:?}: {e}"))?
        .keep();
    eprintln!("{label}: artifacts {directory:?}");
    let mut files = serde_json::Map::new();
    for (name, bytes) in [("input.3mf", &project), ("orca.gcode", &reference)] {
        if let Ok(bytes) = bytes {
            save(&directory, &mut files, name, bytes)?;
        }
    }
    let mut evidence = EVIDENCE;
    let mut comparator = "golden::compare_ordered_bytes_generator_only";
    let mut compare = |btt: bool, reference: &[u8], actual: &[u8]| {
        if btt {
            evidence = "ordered_bytes_exact";
            comparator = "golden::first_difference (raw bytes)";
            crate::golden::first_difference(reference, actual)
                .map_or(Ok(()), |difference| Err(difference.to_string()))
        } else {
            crate::golden::compare_ordered_bytes_generator_only(reference, actual)
        }
    };
    let mut outcome = match (project, reference) {
        (Ok(project), Ok(reference)) if !project.is_empty() && !reference.is_empty() => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .map_err(|e| e.to_string())?;
            match runtime.block_on(crate::runner::application::slice_project(
                project,
                ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
                ares_core::SlicerContext::new(0),
            )) {
                Ok(actual) => {
                    // Persist BOTH full supplied streams before the strict byte comparator.
                    save(&directory, &mut files, "ares.gcode", &actual)?;
                    if actual.is_empty() {
                        crate::ares_error(label, "Ares produced empty output".into())
                    } else {
                        let settings: ares_core::ProjectSettings =
                            serde_json::from_value(Value::Object(
                                crate::runner::application::settings(project)
                                    .map_err(|error| error.to_string())?,
                            ))
                            .map_err(|error| error.to_string())?;
                        let comparison = compare(
                            settings
                                .printer
                                .remaining
                                .thumbnails
                                .as_str()
                                .contains("BTT_TFT"),
                            reference,
                            &actual,
                        );
                        match comparison {
                            Ok(()) => crate::pass(label),
                            Err(difference) => crate::divergence(label, difference),
                        }
                    }
                }
                Err(error) => crate::ares_error(label, error.to_string()),
            }
        }
        (Ok(_), Ok(_)) => crate::ares_error(label, "empty project or reference bytes".into()),
        (project, reference) => crate::ares_error(
            label,
            [project.err(), reference.err()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    };
    if outcome.status != "PASS" {
        save(
            &directory,
            &mut files,
            "error.txt",
            outcome.detail.as_bytes(),
        )?;
    }
    let manifest = json!({
        "schema": 1,
        "label": label,
        "evidence": evidence,
        "comparator": comparator,
        "not_checked": ["all-printer/default/domain inventory", "requested-versus-effective config coverage",
            "all plates and artifact inventory", "reference producer identity"],
        "status": outcome.status,
        "detail": outcome.detail,
        "source": source,
        "reference_provenance": {"status": "unknown", "reason": "cached bytes do not establish producer identity"},
        "ares_build": build_identity()?,
        "files": files,
    });
    write(
        &directory.join("manifest.json"),
        &serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )?;
    outcome.artifacts = Some(directory);
    Ok(outcome)
}

fn save(
    directory: &Path,
    files: &mut serde_json::Map<String, Value>,
    name: &str,
    bytes: &[u8],
) -> Result<(), String> {
    write(&directory.join(name), bytes)?;
    files.insert(
        name.into(),
        json!({"bytes": bytes.len(), "sha256": hex(&Sha256::digest(bytes))}),
    );
    Ok(())
}
