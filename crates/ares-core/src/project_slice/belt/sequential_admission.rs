use crate::project::effective_config::types::BoundedResolvedProjectConfig;

pub(super) fn admits(resolved: &BoundedResolvedProjectConfig, marked_count: usize) -> bool {
    resolved.usage.supported_used_filaments.len() == 1 && marked_count == 0
}
