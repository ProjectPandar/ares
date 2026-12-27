use std::{fs, io::Write, path::Path};

use ares_core::StlExport;

use crate::{CliFailure, diagnostics::DiagnosticLog, failure::StlExportFailure};

use super::validate::stl_failure;

/// Create the STL output directory when missing and write every artifact.
/// `OrcaSlicer.cpp:8482-8496,8353-8356` and `TriangleMesh.cpp:1793-1799`.
pub(super) fn write_artifacts(
    dir: &Path,
    artifacts: Vec<StlExport>,
    report_path: &Path,
    diagnostics: &mut DiagnosticLog,
) -> Result<(), CliFailure> {
    let write_failed = |path: &Path, err| {
        stl_failure(
            report_path,
            StlExportFailure::Output,
            format!("Model export to {} failed: {err}", path.display()),
        )
    };
    if !artifacts.is_empty()
        && !dir.exists()
        && let Err(err) = fs::create_dir_all(dir)
    {
        diagnostics.error(format_args!(
            "output_filepath: failed to create output directory {}: {err}",
            dir.display()
        ));
        return Err(CliFailure::stl_export_output_directory(report_path));
    }
    if let Some(reason) = artifacts
        .iter()
        .find_map(|artifact| artifact.settings_parse_error.as_deref())
    {
        diagnostics.embedded_settings_parse_error(reason);
    }
    for artifact in artifacts {
        let path = dir.join(&artifact.filename);
        // Never open or create a path derived from a name containing a platform
        // separator; Native's failed open is reported identically.
        let opened = if artifact.filename.chars().any(std::path::is_separator) {
            None
        } else {
            fs::File::create(&path).ok()
        };
        let Some(mut file) = opened else {
            let filename = path.strip_prefix(".").unwrap_or(&path);
            diagnostics.error(format_args!(
                "its_write_stl_binary: Couldn't open {} for writing",
                filename.display()
            ));
            continue;
        };
        file.write_all(&artifact.bytes)
            .map_err(|err| write_failed(&path, err))?;
    }
    Ok(())
}
