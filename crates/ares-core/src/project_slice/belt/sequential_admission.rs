use crate::{Project, project::effective_config::types::BoundedResolvedProjectConfig};

pub(super) fn admits(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    marked_count: usize,
) -> bool {
    let settings = &resolved.views.full;
    resolved.usage.supported_used_filaments.len() == 1
        && marked_count == 0
        && !settings.process.print.spiral_mode.0
        && project.curr_plate_custom_gcodes().gcodes.is_empty()
        && resolved
            .objects
            .iter()
            .filter(|object| !object.print_objects.is_empty())
            .all(|object| {
                !object.object.enable_support.0 && !super::brim::enabled(settings, &object.object)
            })
}
