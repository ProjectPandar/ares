//! Cooperative cancellation token (`PrintBase.hpp:367-377,508-514,550-555`).

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::SliceError;

/// `PrintBase::canceled()` / `PrintTryCancel` (`PrintBase.hpp:367-377,508-514,550-555`):
/// lightweight, thread-safe cooperative cancellation token.
#[derive(Clone)]
pub struct CancelToken {
    canceled: Arc<AtomicBool>,
    poll: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self {
            canceled: Arc::new(AtomicBool::new(false)),
            poll: None,
        }
    }
}

impl fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CancelToken")
            .field("canceled", &self.is_canceled())
            .finish()
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// A token whose `is_canceled` also polls an external flag until it is set.
    pub fn with_poll(poll: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self {
            canceled: Arc::new(AtomicBool::new(false)),
            poll: Some(Arc::new(poll)),
        }
    }

    /// Marks the computation canceled (`PrintBase::cancel`, `PrintBase.hpp:510`).
    #[inline]
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Relaxed);
    }

    /// Returns `true` if cancellation was requested (`PrintBase::canceled`, `PrintBase.hpp:508`).
    #[inline]
    pub fn is_canceled(&self) -> bool {
        if self.canceled.load(Ordering::Relaxed) {
            return true;
        }
        if let Some(poll) = &self.poll
            && poll()
        {
            self.canceled.store(true, Ordering::Relaxed);
            return true;
        }
        false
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
