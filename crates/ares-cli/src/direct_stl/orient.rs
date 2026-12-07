use clap::CommandFactory;

use crate::args::{Cli, DirectSliceArgs};

pub(crate) fn check_scope(cli: &Cli) {
    let args = &cli.direct;
    if cli.command.is_none()
        && args.orient.is_some()
        && args.export_3mf.is_none()
        && !args.export_stl
        && !supports_slice_orientation(args)
    {
        Cli::command()
            .mut_arg("orient", |arg| arg.requires("model_export"))
            .get_matches();
    }
}

fn supports_slice_orientation(args: &DirectSliceArgs) -> bool {
    matches!(args.orient, Some(0 | 1))
        && args.selection.is_some()
        && args.outputdir.is_some()
        && args.load_settings.is_some()
        && args.load_filaments.is_some()
        && args.export_settings.is_none()
        && matches!(args.inputs.as_slice(), [input] if crate::input_extension(input).as_deref() == Some("stl"))
}
