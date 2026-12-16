use crate::{ProjectObject, SliceError, project::effective_config::types::ResolvedProjectObject};

pub(super) fn validate(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
) -> Result<(), SliceError> {
    if resolved_objects.iter().any(|resolved| {
        (0..resolved.print_objects.len()).any(|index| {
            let source = resolved.schedule_source(index, source_objects);
            source.layer_height_profile().is_empty()
                && source
                    .layer_config_ranges()
                    .iter()
                    .any(|range| range.layer_height().is_some())
                && source
                    .layer_config_ranges()
                    .iter()
                    .any(|range| range.layer_height().is_none())
        })
    }) {
        // Slicing.cpp:249 is undefined without height; profile selection retains
        // this rejection if a nonempty stored profile must regenerate.
        return unsupported("layer_config_ranges");
    }
    Ok(())
}

fn unsupported<T>(key: &str) -> Result<T, SliceError> {
    Err(SliceError::UnsupportedProjectFeature(key.to_owned()))
}
