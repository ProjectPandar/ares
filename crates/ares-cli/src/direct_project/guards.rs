use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::CliPresetProject;

use crate::args::DirectSliceArgs;

pub(super) fn selection(args: &DirectSliceArgs) -> i32 {
    args.selection
        .expect("--slice is required without a subcommand")
}

pub(super) fn output_path(args: &DirectSliceArgs, selection: i32) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new(""))
        .join(format!("plate_{}.gcode", selection.max(1)))
}

pub(super) fn read_input(
    args: &DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(Arc<Vec<u8>>, Option<CliPresetProject>), crate::failure::CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let (preloaded_bytes, preloaded_project) = admission.take_with_bytes();
    let bytes = match preloaded_bytes {
        Some(bytes) => bytes,
        None => match std::fs::read(&args.inputs[0]) {
            Ok(bytes) => Arc::new(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(crate::failure::CliFailure::missing_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    output,
                ));
            }
            Err(error) => return Err(error.into()),
        },
    };
    Ok((bytes, preloaded_project))
}
