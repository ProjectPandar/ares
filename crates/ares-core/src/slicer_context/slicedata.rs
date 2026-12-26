use super::SlicerContext;

/// Diagnostic events emitted when `--load-slicedata` falls back on a plate or object
/// (`OrcaSlicer.cpp:7095-7099`, `Print.cpp:3405`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SliceDataFallback {
    PlateError { plate: u32, ret: i32 },
    MissingSharedObject { loaded_id: u32 },
}

impl<'a> SlicerContext<'a> {
    /// Logs per-plate `Print::load_cached_data` fallback codes (`OrcaSlicer.cpp:7095-7099`)
    /// and missing-object warnings (`Print.cpp:3405`).
    #[must_use]
    pub fn with_cli_slicedata_fallback(mut self, callback: &'a dyn Fn(SliceDataFallback)) -> Self {
        self.cli_slicedata_fallback = Some(callback);
        self
    }

    /// Enables move recording and per-plate statistics JSON capture for `--export-statistics`
    /// (`OrcaSlicer.cpp:1621-1622,7208,7345`).
    #[must_use]
    pub fn with_export_statistics(mut self, enabled: bool) -> Self {
        self.export_statistics = enabled;
        self
    }
}
