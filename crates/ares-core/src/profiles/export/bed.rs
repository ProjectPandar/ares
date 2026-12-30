//! `append_printer_bed_assets` (`PresetBundle.cpp:2543-2590`).

use std::collections::BTreeMap;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

const SLOTS: [(&str, &str); 2] = [
    ("bed_custom_texture", "texture"),
    ("bed_custom_model", "model"),
];

pub(super) struct BedAssets {
    pub(super) entries: Vec<(String, Vec<u8>)>,
    pub(super) manifest: BTreeMap<String, String>,
}

fn allowed_extension(option: &str, ext: &str) -> bool {
    if option == "bed_custom_texture" {
        ext.eq_ignore_ascii_case(".png") || ext.eq_ignore_ascii_case(".svg")
    } else {
        ext.eq_ignore_ascii_case(".stl")
    }
}

fn extension<'a>(value: &'a str, option: &str) -> Option<&'a str> {
    let base = value.rfind(['/', '\\']).map_or(0, |slash| slash + 1);
    let dot = value.rfind('.')?;
    if dot < base || dot + 1 >= value.len() {
        return None;
    }
    let ext = &value[dot..];
    allowed_extension(option, ext).then_some(ext)
}

pub(super) fn collect(
    printer: &ProjectSettingsRaw,
    bed_files: &BTreeMap<String, Vec<u8>>,
) -> BedAssets {
    let mut entries = Vec::new();
    let mut manifest = BTreeMap::new();
    for (option, stem) in SLOTS {
        let Some(RawConfigValue::Text(value)) = printer.get(option) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let Some(ext) = extension(value, option) else {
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
