use std::num::ParseIntError;

use crate::args::DirectSliceArgs;

pub(crate) fn parse_mode(value: &str) -> Result<u8, ParseIntError> {
    // OrcaSlicer.cpp:4973–5003 leaves the automatic decision unchanged for other ints.
    Ok(match value.parse::<i32>()? {
        0 => 0,
        1 => 1,
        _ => 2,
    })
}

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
        && match args.inputs.as_slice() {
            [] => false,
            // OrcaSlicer.cpp:4987-4996 orients every loaded object, 3MF objects included.
            [input] if crate::input_extension(input).as_deref() == Some("3mf") => true,
            inputs => inputs
                .iter()
                .all(|input| crate::input_extension(input).as_deref() == Some("stl")),
        }
}
