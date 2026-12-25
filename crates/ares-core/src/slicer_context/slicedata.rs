use super::SlicerContext;

impl<'a> SlicerContext<'a> {
    /// Logs per-plate `Print::load_cached_data` fallback codes (`OrcaSlicer.cpp:7095-7099`)
    /// and switches that plate to normal slicing.
    #[must_use]
    pub fn with_cli_slicedata_fallback(mut self, callback: &'a dyn Fn(u32, i32)) -> Self {
        self.cli_slicedata_fallback = Some(callback);
        self
    }
}
