use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::CliFailure;

pub(super) fn read_model<'a>(
    path: &'a Path,
    output: &Path,
) -> Result<(Vec<u8>, &'a str), CliFailure> {
    let failed = |detail| CliFailure::project_export(output, false, detail);
    let input = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                output,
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

pub(super) fn read_models<'a>(
    paths: &'a [PathBuf],
    output: &Path,
) -> Result<Vec<(Vec<u8>, &'a str)>, CliFailure> {
    paths.iter().map(|path| read_model(path, output)).collect()
}

pub(super) fn version_report(args: &crate::args::DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json")
}
