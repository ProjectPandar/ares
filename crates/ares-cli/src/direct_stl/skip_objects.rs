use crate::args::DirectSliceArgs;

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if !args.skip_objects.is_empty()
        && args
            .inputs
            .iter()
            .any(|input| crate::input_extension(input).as_deref() != Some("stl"))
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--skip-objects requires direct STL slicing",
        )
        .exit();
    }
}

pub(super) fn matches_fresh_stl(ids: &[i32]) -> bool {
    // Model.hpp:1435 initializes the loaded ID of a fresh instance to zero.
    ids.contains(&0)
}
