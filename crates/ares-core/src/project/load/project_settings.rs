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
                let reason = if bytes.trim_ascii() == b"{" {
                    "[json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal".to_owned()
                } else {
                    format!("[json.exception.parse_error.101] parse error: {error}")
                };
                let mut raw = ProjectSettingsRaw::default();
                raw.set_embedded_parse_error(reason);
                (raw, Vec::new())
            }
        }
    }))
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
