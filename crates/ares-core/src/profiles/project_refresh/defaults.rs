use std::collections::BTreeMap;

use super::keys;
use crate::{ProfileKind, SliceError, project::raw_settings::RawConfigValue};

pub(in crate::profiles) fn default_preset_fields(
    kind: ProfileKind,
) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
    let mut fields = BTreeMap::new();
    for key in keys::names(kind) {
        if let Some(value) = keys::default_value(key)? {
            fields.insert(key.to_owned(), value);
        }
    }
    Ok(fields)
}

/// Preset.cpp: source-owned print, filament and printer option membership.
pub(crate) fn preset_owns_option(kind: ProfileKind, key: &str) -> bool {
    keys::names(kind).any(|name| name == key)
}
