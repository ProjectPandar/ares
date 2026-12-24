use std::{
    fs,
    path::{Path, PathBuf},
};

use super::validate::stl_failure;
use crate::{CliFailure, failure::StlExportFailure};

/// Read positional inputs and apply the saved-first-3MF admission order.
pub(super) fn read_inputs<'a>(
    inputs: &'a [PathBuf],
    report_path: &Path,
    allow_newer_file: bool,
    first_admitted: bool,
) -> Result<Vec<(Vec<u8>, &'a str)>, CliFailure> {
    let failure = |kind, detail| stl_failure(report_path, kind, detail);
    let any_later_3mf = inputs.iter().skip(1).any(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    });
    let mut files = Vec::with_capacity(inputs.len());
    for (index, path) in inputs.iter().enumerate() {
        let bytes = fs::read(path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                report_path,
            ),
            _ => failure(StlExportFailure::Input, err.to_string()),
        })?;
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                failure(
                    StlExportFailure::Unsupported,
                    "invalid source filename".to_owned(),
                )
            })?;
        let is_3mf = Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        if inputs.len() > 1
            && index == 0
            && (is_3mf || any_later_3mf)
            && !(is_3mf && first_admitted)
        {
            crate::project_checks::admit_leading_input(
                &bytes,
                filename,
                path,
                (allow_newer_file, false),
                (report_path, report_path, inputs),
            )?;
        } else if inputs.len() > 1
            && index > 0
            && is_3mf
            && ares_core::is_bbl_family_3mf_input(&bytes)
        {
            return Err(CliFailure::invalid_file_list_order(report_path));
        } else if index + 1 < inputs.len() && !(index == 0 && is_3mf && first_admitted) {
            crate::project_checks::admit_leading_input(
                &bytes,
                filename,
                path,
                (allow_newer_file, false),
                (report_path, report_path, inputs),
            )?;
        }
        files.push((bytes, filename));
    }
    Ok(files)
}
