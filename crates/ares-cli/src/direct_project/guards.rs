use std::path::{Path, PathBuf};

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
