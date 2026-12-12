//! Cooperative cancellation token (`PrintBase.hpp:367-377,508-514,550-555`).

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::SliceError;

/// `PrintBase::canceled()` / `PrintTryCancel` (`PrintBase.hpp:367-377,508-514,550-555`):
/// lightweight, thread-safe cooperative cancellation token.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the computation canceled (`PrintBase::cancel`, `PrintBase.hpp:510`).
    #[inline]
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Returns `true` if cancellation was requested (`PrintBase::canceled`, `PrintBase.hpp:508`).
    #[inline]
    pub fn is_canceled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Returns `Err(SliceError::Canceled)` when canceled (`PrintBase::throw_if_canceled`,
    /// `PrintBase.hpp:552`).
    #[inline]
    pub fn check(&self) -> Result<(), SliceError> {
        if self.is_canceled() {
            Err(SliceError::Canceled)
        } else {
            Ok(())
        }
    }
}
