use std::collections::BTreeMap;

use serde::Deserialize;

/// Reads `resources/printers/bambu_filament_ids.json` (`BBLPrinterAgent.cpp:58-83`).
/// A malformed table leaves the map empty and ids pass through untranslated.
#[derive(Default, Deserialize)]
pub(crate) struct BambuFilamentIds {
    filaments: BTreeMap<String, BambuFilamentId>,
}

#[derive(Deserialize)]
struct BambuFilamentId {
    bambu_id: String,
}

impl BambuFilamentIds {
    pub(crate) fn parse(input: &[u8]) -> Self {
        serde_json::from_slice(input).unwrap_or_default()
    }

    pub(crate) fn translate<'a>(&'a self, orca_id: &'a str) -> &'a str {
        self.filaments
            .get(orca_id)
            .map_or(orca_id, |entry| entry.bambu_id.as_str())
    }

    pub(crate) fn into_translations(self) -> BTreeMap<String, String> {
        self.filaments
            .into_iter()
            .map(|(orca_id, entry)| (orca_id, entry.bambu_id))
            .collect()
    }
}
