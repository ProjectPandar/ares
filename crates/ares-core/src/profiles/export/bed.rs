//! `append_printer_bed_assets` (`PresetBundle.cpp:2543-2590`).

use std::collections::BTreeMap;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(super) struct BedAssets {
    pub(super) entries: Vec<(String, Vec<u8>)>,
    pub(super) manifest: BTreeMap<String, String>,
}

pub(super) fn collect(
    printer: &ProjectSettingsRaw,
    bed_files: &BTreeMap<String, Vec<u8>>,
) -> BedAssets {
    let mut entries = Vec::new();
    let mut manifest = BTreeMap::new();
    for (option, stem) in super::super::bed_asset::SLOTS {
        let Some(RawConfigValue::Text(value)) = printer.get(option) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let Some(ext) = super::super::bed_asset::bed_asset_extension(value, option) else {
            continue;
        };
        let Some(bytes) = bed_files.get(value) else {
            continue;
        };
        let zip_name = format!("bed/0/{stem}{ext}");
        manifest.insert(option.to_owned(), zip_name.clone());
        entries.push((zip_name, bytes.clone()));
    }
    BedAssets { entries, manifest }
}
