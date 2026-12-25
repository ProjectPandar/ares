use super::super::{ArchiveLimits, ProjectArchive};
use super::{ConfigSubstitution, PROJECT_SETTINGS_PATH, read_optional};
use crate::SliceError;
use crate::project::raw_settings::ProjectSettingsRaw;

pub(super) fn read_project_settings(
    archive: &mut ProjectArchive<'_>,
) -> Result<Option<(ProjectSettingsRaw, Vec<ConfigSubstitution>)>, SliceError> {
    // bbs_3mf.cpp:2806-2810: a failed `load_from_json` records the error
    // and returns; the caller at :2042-2044 continues with the config as
    // it stands (empty here, completed from defaults downstream at
    // OrcaSlicer.cpp:4255-4256). The recorded error is only logged
    // upstream (`log_errors`, bbs_3mf.cpp:9579); it never fails the load.
    Ok(read_optional(archive, PROJECT_SETTINGS_PATH)?.map(|bytes| {
        match ProjectSettingsRaw::from_embedded_json(&bytes) {
            Ok(loaded) => loaded,
            Err(error) => {
                let reason = format_embedded_parse_error(&bytes, &error);
                let mut raw = ProjectSettingsRaw::default();
                raw.set_embedded_parse_error(reason);
                (raw, Vec::new())
            }
        }
    }))
}

fn format_embedded_parse_error(bytes: &[u8], error: &dyn std::fmt::Display) -> String {
    if bytes.trim_ascii() == b"{" {
        return "[json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal".to_owned();
    }
    if let Some(reason) = unclosed_string_error(bytes) {
        return reason;
    }
    format!("[json.exception.parse_error.101] parse error: {error}")
}

/// Mirror `nlohmann::detail::lexer::scan_string` (`json.hpp`) for a JSON string
/// truncated at EOF: report 1-based line/column of EOF and the raw slice from
/// the opening quote to EOF.
fn unclosed_string_error(bytes: &[u8]) -> Option<String> {
    let mut in_string = false;
    let mut escaped = false;
    let mut string_start = 0usize;
    let mut line = 1usize;
    let mut column = 1usize;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else if byte == b'"' {
            in_string = true;
            string_start = index;
        }
    }
    if !in_string {
        return None;
    }
    let last_read = std::str::from_utf8(&bytes[string_start..]).ok()?;
    Some(format!(
        "[json.exception.parse_error.101] parse error at line {line}, column {column}: syntax error while parsing value - invalid string: missing closing quote; last read: '{last_read}'"
    ))
}

/// Read embedded project settings for paths that use the saved-export
/// settings fallback rather than the full project loader. A missing member
/// takes the same empty-config path as `load_project_from_archive`.
pub(crate) fn read_embedded_project_settings(
    input: &[u8],
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    Ok(read_project_settings(&mut archive)?.unwrap_or_default().0)
}
