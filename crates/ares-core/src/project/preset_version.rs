use crate::{ORCA_SLICER_COMPATIBILITY_VERSION, SliceError};

use super::{
    ArchiveLimits, ProjectArchive, model_identity::ModelIdentity, model_xml::ModelMetadata,
};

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

pub(super) fn check_root_model_metadata(entries: &[ModelMetadata]) -> Result<(), SliceError> {
    check_entries(entries.iter())
}

fn check_identity(identity: &ModelIdentity) -> Result<(), SliceError> {
    check_entries(identity.metadata())
}

fn check_entries<'a>(
    entries: impl DoubleEndedIterator<Item = &'a ModelMetadata>,
) -> Result<(), SliceError> {
    let entries: Vec<_> = entries.collect();
    let orca = entries
        .iter()
        .rfind(|entry| entry.name == "OrcaSlicer")
        .and_then(|entry| major_minor(&entry.value));
    let file = orca.or_else(|| {
        entries
            .iter()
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

struct ParsedVersion<'a> {
    core: (i32, i32, i32),
    prerelease: Option<&'a str>,
    metadata: Option<&'a str>,
}

// Semver.hpp::parse/to_string; deps_src/semver/semver.c::semver_parse_version.
fn parse_parts(value: &str) -> Option<ParsedVersion<'_>> {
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
    Some(ParsedVersion {
        core: (parts[0], parts[1], patch),
        prerelease,
        metadata,
    })
}

pub(crate) fn parse(value: &str) -> Option<String> {
    let ParsedVersion {
        core: (major, minor, patch),
        prerelease,
        metadata,
    } = parse_parts(value)?;
    let mut result = format!("{major}.{minor}.{}.{}", patch / 100, patch % 100);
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

/// Semver ordering against a release `(major, minor, patch)`
/// (`deps_src/semver/semver.c::semver_compare`; `OrcaSlicer.cpp:1781-1795`).
pub(crate) fn older_than(value: &str, target: (i32, i32, i32)) -> bool {
    let Some(parsed) = parse_parts(value) else {
        return false;
    };
    parsed.core < target || (parsed.core == target && parsed.prerelease.is_some())
}

fn major_minor(value: &str) -> Option<(i32, i32)> {
    let parsed = parse_parts(value)?;
    Some((parsed.core.0, parsed.core.1))
}
