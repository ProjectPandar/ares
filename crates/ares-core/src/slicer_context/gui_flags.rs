impl super::SlicerContext<'_> {
    #[must_use]
    pub fn with_slicedata_load(mut self, load: crate::SliceDataLoad) -> Self {
        self.slicedata_load = Some(load);
        self
    }

    #[must_use]
    pub(crate) fn with_gui_toolpath_outside_ok(mut self, enabled: bool) -> Self {
        self.gui_toolpath_outside_ok = enabled;
        self
    }
}
