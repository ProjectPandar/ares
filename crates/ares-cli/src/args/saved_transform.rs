use ares_core::CliSavedProjectTransform;

use super::DirectSliceArgs;

#[derive(clap::Args)]
#[group(multiple = false)]
pub(crate) struct SavedTransformArgs {
    /// Uniformly scale the volumes of the selected saved 3MF plate.
    #[arg(long, allow_negative_numbers = true, overrides_with = "scale")]
    scale: Option<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around Z in degrees.
    #[arg(long, allow_negative_numbers = true, overrides_with = "rotate")]
    rotate: Option<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around X in degrees.
    #[arg(long, allow_negative_numbers = true, overrides_with = "rotate_x")]
    rotate_x: Option<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around Y in degrees.
    #[arg(long, allow_negative_numbers = true, overrides_with = "rotate_y")]
    rotate_y: Option<f64>,
}

impl SavedTransformArgs {
    pub(crate) fn selected(&self) -> Option<CliSavedProjectTransform> {
        self.scale
            .map(CliSavedProjectTransform::Scale)
            .or_else(|| self.rotate.map(CliSavedProjectTransform::RotateZ))
            .or_else(|| self.rotate_x.map(CliSavedProjectTransform::RotateX))
            .or_else(|| self.rotate_y.map(CliSavedProjectTransform::RotateY))
    }
}

pub(super) fn validate_route(args: &DirectSliceArgs) {
    use CliSavedProjectTransform::{RotateX, RotateY, RotateZ, Scale};
    let option = match args.saved_transform.selected() {
        None => return,
        Some(Scale(_)) => "--scale",
        Some(RotateZ(_)) => "--rotate",
        Some(RotateX(_)) => "--rotate-x",
        Some(RotateY(_)) => "--rotate-y",
    };
    let saved_project_slice = args.selection.is_some_and(|plate| plate > 0)
        && matches!(args.inputs.as_slice(), [input] if input.extension().is_some_and(|ext| ext == "3mf"))
        && args.outputdir.is_some()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && args.load_settings.is_none()
        && args.load_filaments.is_none()
        && !args.uptodate;
    if !saved_project_slice {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            format!("{option} requires a saved 3MF with --slice <positive plate> and --outputdir, without preset replacement, refresh, or export"),
        )
        .exit();
    }
}
