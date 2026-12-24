use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::CliFailure;

pub(super) fn read_model<'a>(
    path: &'a Path,
    output: &Path,
    report: &Path,
) -> Result<(Vec<u8>, &'a str), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let failed = |detail| CliFailure::project_export(output, false, detail);
    let input = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                report,
            ));
        }
        Err(err) => return Err(failed(err.to_string())),
    };
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| failed("invalid source filename".to_owned()))?;
    Ok((input, filename))
}

pub(super) fn version_report(args: &crate::args::DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json")
}
