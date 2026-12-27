use crate::{
    ProjectObject,
    project::effective_config::{
        types::ResolvedProjectObject,
        usage::{append_object_filaments, has_brim, object_usage_input},
    },
};

/// Zero-based logical filament slot indices for each resolved print object
/// (`Print.cpp:696-727`); callers index `filament_is_mixed` with them directly.
pub(crate) fn collect_project_object_extruders(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    logical_filament_count: usize,
) -> Vec<Vec<usize>> {
    let has_brim = resolved_objects.iter().any(|resolved| {
        has_brim(
            &resolved.object,
            source_objects[resolved.source_object_index].has_brim_points(),
        )
    });

    resolved_objects
        .iter()
        .map(|resolved| {
            let source = &source_objects[resolved.source_object_index];
            let input = object_usage_input(source, resolved);
            let mut extruders = Vec::new();
            append_object_filaments(&mut extruders, &input, has_brim, logical_filament_count);
            extruders.sort_unstable();
            extruders.dedup();
            extruders
        })
        .collect()
}
