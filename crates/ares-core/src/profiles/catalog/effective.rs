use super::Catalog;
use crate::SliceError;

impl Catalog {
    /// Effective `filament_id` over the inheritance chain (`Preset.cpp:1907-1909`):
    /// a user preset inheriting a parent takes the parent's id; the last system
    /// preset in the chain decides, otherwise the user root's own id.
    pub(in crate::profiles) fn effective_id(&self, position: usize) -> Result<String, SliceError> {
        let chain = self.chain_positions(position)?;
        let base = chain
            .iter()
            .rposition(|&position| !self.is_user_scope(position))
            .unwrap_or(0);
        Ok(chain[..=base]
            .iter()
            .rev()
            .filter_map(|&position| self.document(position).fields.get("filament_id")?.token())
            .find(|id| !id.is_empty())
            .unwrap_or_default())
    }
}
