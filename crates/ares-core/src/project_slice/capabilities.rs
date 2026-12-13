use crate::{
    ProjectObject, SliceError,
    project::{PreciseSeamType, effective_config::types::ResolvedProjectObject},
};

pub(super) fn validate(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    belt_printer: bool,
) -> Result<(), SliceError> {
    if resolved_objects.iter().any(|resolved| {
        source_objects[resolved.source_object_index]
            .layer_height_profile()
            .is_empty()
            && source_objects[resolved.source_object_index]
                .layer_config_ranges()
                .iter()
                .any(|range| range.layer_height().is_some())
            && source_objects[resolved.source_object_index]
                .layer_config_ranges()
                .iter()
                .any(|range| range.layer_height().is_none())
    }) {
        // Slicing.cpp:249 is undefined without height; profile selection retains
        // this rejection if a nonempty stored profile must regenerate.
        return unsupported("layer_config_ranges");
    }
    // Strong precise seam is ported (`GCode/PreciseSeam.cpp` strong half);
    // weak precise-seam types and any precise volume on a belt printer
    // stay refused instead of slicing a precise-seam helper as a plain
    // modifier (belt interaction unmeasured).
    let precise_volumes = |resolved: &ResolvedProjectObject| {
        source_objects[resolved.source_object_index]
            .volumes()
            .iter()
            .filter_map(|volume| volume.precise_seam())
    };
    if resolved_objects.iter().any(|resolved| {
        precise_volumes(resolved).any(|mode| {
            belt_printer
                || matches!(
                    mode,
                    PreciseSeamType::Enforced | PreciseSeamType::Blocked | PreciseSeamType::Neutral
                )
        })
    }) {
        return unsupported("precise_seam");
    }
    Ok(())
}

fn unsupported<T>(key: &str) -> Result<T, SliceError> {
    Err(SliceError::UnsupportedProjectFeature(key.to_owned()))
}
