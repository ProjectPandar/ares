use ares_core::CliSavedProjectTransform;
use clap::ArgMatches;

use super::DirectSliceArgs;

#[derive(clap::Args)]
pub(crate) struct SavedTransformArgs {
    /// Uniformly scale the volumes of the selected saved 3MF plate.
    #[arg(long, allow_negative_numbers = true)]
    scale: Vec<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around Z in degrees.
    #[arg(long, allow_negative_numbers = true)]
    rotate: Vec<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around X in degrees.
    #[arg(long, allow_negative_numbers = true)]
    rotate_x: Vec<f64>,
    /// Rotate the volumes of the selected saved 3MF plate around Y in degrees.
    #[arg(long, allow_negative_numbers = true)]
    rotate_y: Vec<f64>,
    #[arg(skip)]
    ordered: Vec<CliSavedProjectTransform>,
}

impl SavedTransformArgs {
    pub(crate) fn ordered(&self) -> &[CliSavedProjectTransform] {
        &self.ordered
    }

    fn resolve_order(&mut self, matches: &ArgMatches) {
        use CliSavedProjectTransform::{RotateX, RotateY, RotateZ, Scale};
        // Config.cpp:1865–1872,1910–1917 keeps the first key position and the last scalar.
        let mut indexed: Vec<_> = [
            ("scale", self.scale.last().copied().map(Scale)),
            ("rotate", self.rotate.last().copied().map(RotateZ)),
            ("rotate_x", self.rotate_x.last().copied().map(RotateX)),
            ("rotate_y", self.rotate_y.last().copied().map(RotateY)),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.zip(matches.index_of(key)))
        .collect();
        indexed.sort_unstable_by_key(|&(_, position)| position);
        self.ordered = indexed
            .into_iter()
            .map(|(transform, _)| transform)
            .collect();
    }
}

pub(super) fn resolve_route(args: &mut DirectSliceArgs, matches: &ArgMatches) {
    use CliSavedProjectTransform::{RotateX, RotateY, RotateZ, Scale};
    args.saved_transform.resolve_order(matches);
    let transforms = args.saved_transform.ordered();
    let option = match transforms {
        [] => return,
        [Scale(_)] => "--scale",
        [RotateZ(_)] => "--rotate",
        [RotateX(_)] => "--rotate-x",
        [RotateY(_)] => "--rotate-y",
        [Scale(_), RotateZ(_)] | [RotateZ(_), Scale(_)] => "--scale and --rotate",
        _ => clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--rotate-x and --rotate-y cannot be combined with another saved volume transform",
        )
        .exit(),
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
