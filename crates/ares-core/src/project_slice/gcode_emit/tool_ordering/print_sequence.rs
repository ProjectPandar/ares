//! `ParameterUtils.cpp:17-48` (v2.5.5): other-layer print sequence items.

use crate::OrcaInt;

pub(super) fn rows(count: i32, configured: &[OrcaInt]) -> Vec<&[OrcaInt]> {
    if count <= 0 || configured.is_empty() {
        return Vec::new();
    }
    let count = count as usize;
    if !configured.len().is_multiple_of(count) {
        return Vec::new();
    }
    let width = configured.len() / count;
    if width < 3 {
        return Vec::new();
    }
    configured.chunks_exact(width).take(count).collect()
}
