use crate::args::DirectSliceArgs;

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if !args.skip_objects.is_empty()
        && args.export_3mf.is_none()
        && args.inputs.iter().any(|input| {
            !matches!(
                crate::input_extension(input).as_deref(),
                Some("stl" | "3mf")
            )
        })
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--skip-objects requires direct STL slicing",
        )
        .exit();
    }
}

pub(crate) fn matches_fresh_stl(ids: &[i32]) -> bool {
    // Model.hpp:1435 initializes the loaded ID of a fresh instance to zero.
    ids.contains(&0)
}
