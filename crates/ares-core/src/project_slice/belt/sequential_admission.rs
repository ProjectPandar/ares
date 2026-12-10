use crate::{Project, project::effective_config::types::BoundedResolvedProjectConfig};

pub(super) fn admits(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    marked_count: usize,
) -> bool {
    resolved.usage.supported_used_filaments.len() == 1
        && marked_count == 0
        && project.curr_plate_custom_gcodes().gcodes.is_empty()
}
