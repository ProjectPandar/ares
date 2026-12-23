use crate::{ORCA_SLICER_COMPATIBILITY_VERSION, SliceError};

use super::{ArchiveLimits, ProjectArchive, model_identity::ModelIdentity};

/// Checks the root model's application version without deserializing its meshes
/// (`bbs_3mf.cpp:1537-1550, 1944-1947`; `OrcaSlicer.cpp:1758-1779`).
pub fn validate_project_version(
    input: impl AsRef<[u8]>,
    allow_newer_file: bool,
) -> Result<(), SliceError> {
    if allow_newer_file {
        return Ok(());
    }
    let mut archive = ProjectArchive::open(input.as_ref(), ArchiveLimits::PROJECT)?;
    let identity = ModelIdentity::read(&mut archive)?;
    check_identity(&identity)
}

pub(super) fn check_root_model_bytes(bytes: &[u8]) -> Result<(), SliceError> {
    check_identity(&ModelIdentity::from_bytes(bytes)?)
}

fn check_identity(identity: &ModelIdentity) -> Result<(), SliceError> {
    let orca = identity
        .metadata()
        .rfind(|entry| entry.name == "OrcaSlicer")
        .and_then(|entry| major_minor(&entry.value));
    let file = orca.or_else(|| {
        identity
            .metadata()
            .rev()
            .filter(|entry| entry.name == "Application")
            .find_map(|entry| {
                entry
                    .value
                    .strip_prefix("OrcaSlicer-")
                    .or_else(|| entry.value.strip_prefix("BambuStudio-"))
            })
            .and_then(major_minor)
    });
    if let (Some(file), Some(current)) = (file, major_minor(ORCA_SLICER_COMPATIBILITY_VERSION))
        && file > current
    {
        return Err(SliceError::FileVersionNotSupported);
    }
    Ok(())
}

// Semver.hpp::parse/to_string; deps_src/semver/semver.c::semver_parse_version.
pub(crate) fn parse(value: &str) -> Option<String> {
    if value.len() > 255
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
    {
        return None;
    }
    let (number, metadata) = value
        .split_once('+')
        .map_or((value, None), |(number, suffix)| (number, Some(suffix)));
    let (number, prerelease) = number
        .split_once('-')
        .map_or((number, None), |(number, suffix)| (number, Some(suffix)));
    let mut parts = [0_i32; 4];
    let mut count = 0;
    for part in number.split('.') {
        if part.len() > 50 {
            return None;
        }
        *parts.get_mut(count)? = if part.is_empty() {
            0
        } else {
            part.parse().ok()?
        };
        count += 1;
    }
    if count < 2 {
        return None;
    }
    let patch = if count == 4 {
        parts[2].checked_mul(100)?.checked_add(parts[3])?
    } else {
        parts[2]
    };
    let mut result = format!("{}.{}.{}.{}", parts[0], parts[1], patch / 100, patch % 100);
    if let Some(suffix) = prerelease {
        result.push('-');
        result.push_str(suffix);
    }
    if let Some(suffix) = metadata {
        result.push('+');
        result.push_str(suffix);
    }
    Some(result)
}

/// Semver ordering for the legacy BBL wrapping-disable gate
/// (`OrcaSlicer.cpp:1792`: `file_version < Semver(2, 2, 0)`).
pub(crate) fn older_than(value: &str, target: (i32, i32, i32)) -> bool {
    let Some(normalized) = parse(value) else {
        return false;
    };
    let number = normalized.split('+').next().unwrap_or(normalized.as_str());
    let (core, prerelease) = match number.split_once('-') {
        Some((core, _)) => (core, true),
        None => (number, false),
    };
    let mut parts = core.split('.');
    let parse_part = |part: Option<&str>| part.and_then(|value| value.parse::<i32>().ok());
    let (Some(major), Some(minor), Some(patch)) = (
        parse_part(parts.next()),
        parse_part(parts.next()),
        parse_part(parts.next()),
    ) else {
        return false;
    };
    (major, minor, patch) < target || ((major, minor, patch) == target && prerelease)
}

fn major_minor(value: &str) -> Option<(i32, i32)> {
    let normalized = parse(value)?;
    let mut parts = normalized.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}
