use super::PresetCatalogHandle;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_HANDLE_ID: AtomicU64 = AtomicU64::new(1);

pub(super) fn next() -> u64 {
    NEXT_HANDLE_ID.fetch_add(1, Ordering::Relaxed)
}

impl Default for PresetCatalogHandle {
    fn default() -> Self {
        Self::new()
    }
}
