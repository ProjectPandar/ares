use std::sync::Arc;

use serde::Serialize;

use super::super::config::PresetConfig;

#[derive(Clone, Debug, Serialize)]
pub struct PresetRecord {
    pub name: String,
    pub version: String,
    pub default: bool,
    pub system: bool,
    pub external: bool,
    pub project_local: bool,
    pub visible: bool,
    pub dirty: bool,
    pub filament_id: String,
    pub config: PresetConfig,
}
#[derive(Clone, Copy, Debug)]
pub enum LoadAndSelect {
    Always,
    Never,
    OnlyIfModified,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetOutcome {
    ExistingClean,
    ExistingEdited,
    ProjectLocal,
}
#[derive(Clone, Debug, Serialize)]
pub struct PresetCollectionState {
    pub outcome: PresetOutcome,
    pub selected: PresetRecord,
    pub edited: PresetRecord,
    pub dirty: bool,
    pub modified: bool,
    pub dirty_options: Vec<String>,
    #[serde(serialize_with = "serialize_records")]
    pub records: Arc<Vec<PresetRecord>>,
}
fn serialize_records<S: serde::Serializer>(
    records: &Arc<Vec<PresetRecord>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(records.as_slice(), serializer)
}

impl PresetCollectionState {
    pub(in crate::profiles) fn refresh_dirty(&mut self) -> Result<(), crate::SliceError> {
        let (dirty, dirty_options) = self.selected.config.dirty(&self.edited.config)?;
        self.dirty = dirty;
        self.dirty_options = dirty_options;
        self.edited.dirty = dirty;
        self.selected.dirty = dirty;
        Ok(())
    }
}
