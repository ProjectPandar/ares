use super::{LoadAndSelect, PresetConfig, PresetOutcome, PresetRecord, connection};
use serde::Deserialize;
use std::sync::Arc;

pub(super) struct FinishArgs {
    pub(super) index: usize,
    pub(super) outcome: PresetOutcome,
    pub(super) edited_config: Option<PresetConfig>,
    pub(super) modified: bool,
    pub(super) select: LoadAndSelect,
    pub(super) include_records: bool,
}

pub(in super::super) struct SelectionArgs<'a> {
    pub(in super::super) config: PresetConfig,
    pub(in super::super) filename: &'a str,
    pub(in super::super) project_version: &'a str,
    pub(in super::super) filament_id: &'a str,
    pub(in super::super) select: LoadAndSelect,
    pub(in super::super) preserve_compatible: bool,
}

pub(super) fn apply_non_connection(
    target: &mut PresetConfig,
    source: &PresetConfig,
    preserve_compatible: bool,
) {
    for (key, value) in source.0.entries().filter(|(key, _)| {
        !connection(key)
            && !(preserve_compatible
                && matches!(key.as_str(), "compatible_printers" | "compatible_prints"))
    }) {
        target.0.insert(key.clone(), value.clone());
    }
}

pub(super) fn inherited_name(record: &PresetRecord) -> String {
    if record.system {
        record.name.clone()
    } else {
        record.config.string("inherits")
    }
}

pub(super) fn deserialize_arc_records<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Arc<Vec<super::PresetRecord>>, D::Error> {
    Ok(Arc::new(Vec::<super::PresetRecord>::deserialize(
        deserializer,
    )?))
}
