use super::{CancelToken, SlicerContext};
use crate::{
    ProjectSettings, SliceError,
    plugin::{
        PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    project::raw_settings::RawConfigValue,
};

impl<'a> SlicerContext<'a> {
    /// Attaches caller-supplied hooks for the capabilities selected by this slice.
    #[must_use]
    pub fn with_plugin_session(mut self, session: &'a mut PluginSliceSession) -> Self {
        self.plugin_session = Some(session);
        self
    }

    pub(crate) fn has_plugin_session(&self) -> bool {
        self.plugin_session.is_some()
    }

    pub(crate) fn reuses_shared_clone_geometry(&self) -> bool {
        self.plugin_session
            .as_deref()
            .is_none_or(PluginSliceSession::reuses_shared_clone_geometry)
    }

    pub(crate) fn uses_plugin_step(&self, step: SlicingPipelineStep) -> bool {
        self.plugin_session
            .as_deref()
            .is_some_and(|session| session.uses(step))
    }

    pub(crate) fn select_plugins(
        &mut self,
        settings: &ProjectSettings,
        manifest: Option<&RawConfigValue>,
    ) -> Result<(), SliceError> {
        let Some(session) = self.plugin_session.as_deref_mut() else {
            return Ok(());
        };
        session.select(settings, manifest)?;
        if let Some(capture) = self.export_capture.as_deref_mut() {
            capture.selection = Some((Box::new(settings.clone()), manifest.cloned()));
        }
        Ok(())
    }

    pub(crate) fn run_plugin_step(
        &mut self,
        step: SlicingPipelineStep,
        run: impl FnMut(&mut dyn SlicingPipelineHook, &PluginOptions) -> Result<(), PluginError>,
    ) -> Result<(), SliceError> {
        let Some(session) = self.plugin_session.as_deref_mut() else {
            return Ok(());
        };
        session.run_step(step, &self.cancel, run)
    }

    pub(crate) fn plugin_session(&mut self) -> Option<(&mut PluginSliceSession, &CancelToken)> {
        self.plugin_session
            .as_deref_mut()
            .map(|session| (session, &self.cancel))
    }
}
