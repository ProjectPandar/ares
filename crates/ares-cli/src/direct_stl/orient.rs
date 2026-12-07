use crate::args::DirectSliceArgs;

pub(crate) fn supports_slice_orientation(args: &DirectSliceArgs) -> bool {
    if args.orient == Some(2) {
        return args.supports_single_loaded_stl_slice();
    }
    matches!(args.orient, Some(0 | 1))
        && args.selection.is_some()
        && args.outputdir.is_some()
        && args.load_settings.is_some()
        && args.load_filaments.is_some()
        && args.export_settings.is_none()
        && !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}
