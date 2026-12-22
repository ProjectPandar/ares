use super::{SlicerContext, TreeSupportDiagnostic};

impl<'a> SlicerContext<'a> {
    /// Reports typed tree-support warnings while generating support.
    #[must_use]
    pub fn with_tree_support_diagnostic(
        mut self,
        callback: &'a (dyn Fn(TreeSupportDiagnostic) + Sync),
    ) -> Self {
        self.tree_support_diagnostic = Some(callback);
        self
    }

    pub(crate) fn tree_support_diagnostic(
        &self,
    ) -> Option<&'a (dyn Fn(TreeSupportDiagnostic) + Sync)> {
        self.tree_support_diagnostic
    }
}
