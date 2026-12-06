use std::{fs, io, path::Path};

use crate::failure::CliFailure;

pub(super) fn read(path: &Path, output: &Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(CliFailure::missing_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
        Err(_) => Err(CliFailure::invalid_stl_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
    }
}
