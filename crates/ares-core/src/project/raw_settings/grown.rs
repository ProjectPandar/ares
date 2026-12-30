//! Load-local palette-growth state on `ProjectSettingsRaw`: serde passes
//! the document map through unchanged, and equality compares the document
//! only. The grown fact itself is never serialized.

use super::{ProjectSettingsRaw, RawConfigValue};
use serde::Deserialize;
use std::collections::BTreeMap;

impl PartialEq for ProjectSettingsRaw {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl serde::Serialize for ProjectSettingsRaw {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ProjectSettingsRaw {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(
            BTreeMap::<String, RawConfigValue>::deserialize(deserializer)?,
            false,
            None,
            None,
            Vec::new(),
            false,
            None,
        ))
    }
}

impl ProjectSettingsRaw {
    /// Whether a load route already materialized or padded the
    /// `filament_colour` palette (`OrcaSlicer.cpp:3855-3862`).
    pub(crate) fn palette_grown(&self) -> bool {
        self.1
    }

    pub(crate) fn note_palette_grown(&mut self) {
        self.1 = true;
    }
}
