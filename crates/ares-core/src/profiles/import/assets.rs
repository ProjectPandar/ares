//! Validated printer bed assets from `bundle_structure.json`'s `printer_asset`
//! (`PresetBundle.cpp:2338-2538`). Everything invalid is skipped, never refused.

use std::collections::BTreeSet;
use std::io::Cursor;

use serde::{Serialize, Serializer};
use zip::ZipArchive;

use crate::project::raw_settings::RawConfigValue;

const SLOTS: [(&str, &str); 2] = [
    ("bed_custom_texture", "texture"),
    ("bed_custom_model", "model"),
];

/// One validated `printer_asset` file. `name` is the normalized archive member
/// (`bed/<digits>/<stem><ext>`), `bytes` its decompressed payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrinterAssetFile {
    pub option: String,
    pub name: String,
    #[serde(serialize_with = "serialize_bytes")]
    pub bytes: Vec<u8>,
}

pub(super) struct PendingAsset {
    pub(super) option: String,
    pub(super) name: String,
    pub(super) printer_key: String,
}

pub(super) fn zip_slashes(name: &str) -> String {
    name.replace('\\', "/")
}

fn bed_extension_allowed(option: &str, ext: &str) -> bool {
    if option == "bed_custom_texture" {
        ext.eq_ignore_ascii_case(".png") || ext.eq_ignore_ascii_case(".svg")
    } else {
        ext.eq_ignore_ascii_case(".stl")
    }
}

fn bed_asset_extension<'a>(filename: &'a str, option: &str) -> Option<&'a str> {
    let dot = filename.rfind('.')?;
    if dot + 1 >= filename.len() {
        return None;
    }
    let ext = &filename[dot..];
    bed_extension_allowed(option, ext).then_some(ext)
}

fn accepted_bed_zip_name(raw: &str, option: &str, stem: &str) -> Option<String> {
    let name = zip_slashes(raw);
    if name.contains("..") || !name.starts_with("bed/") || name.len() < 8 {
        return None;
    }
    let slash = name[4..].find('/').map(|index| index + 4)?;
    if slash == 4 || name[slash + 1..].contains('/') {
        return None;
    }
    let digits = &name[4..slash];
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let filename = &name[slash + 1..];
    let ext = bed_asset_extension(filename, option)?;
    if filename != format!("{stem}{ext}") {
        return None;
    }
    Some(name)
}

/// Parse the manifest's `printer_asset` object and return only the entries that
/// pass the archive-name and zip-member checks. `zip_names` are slash-normalized.
pub(super) fn pending_assets(manifest: &[u8], zip_names: &BTreeSet<String>) -> Vec<PendingAsset> {
    let Ok(value) =
        serde_json::from_slice::<serde_json::Value>(crate::profiles::without_utf8_bom(manifest))
    else {
        return Vec::new();
    };
    let Some(assets) = value
        .get("printer_asset")
        .and_then(serde_json::Value::as_object)
    else {
        return Vec::new();
    };
    let mut pending = Vec::new();
    for (printer_key, per_printer) in assets {
        if !zip_names.contains(printer_key) {
            continue;
        }
        let Some(per_printer) = per_printer.as_object() else {
            continue;
        };
        for (option, stem) in SLOTS {
            let Some(raw) = per_printer.get(option).and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(name) = accepted_bed_zip_name(raw, option, stem) else {
                continue;
            };
            pending.push(PendingAsset {
                option: option.to_owned(),
                name,
                printer_key: printer_key.clone(),
            });
        }
    }
    pending
}

/// Read one validated member by its exact archive name. Missing/unreadable
/// members are skipped, matching native's warning-and-skip behavior.
pub(super) fn asset_bytes(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let index = (0..archive.len()).find(|&index| {
        archive
            .by_index_raw(index)
            .ok()
            .is_some_and(|file| file.name() == name)
    })?;
    super::read_member(archive, index).ok()
}

pub(super) fn is_machine_profile(
    profile: &std::collections::BTreeMap<String, RawConfigValue>,
) -> bool {
    profile
        .get("type")
        .and_then(RawConfigValue::token)
        .as_deref()
        == Some("machine")
}

pub(super) fn profile_name(
    profile: &std::collections::BTreeMap<String, RawConfigValue>,
) -> Option<String> {
    profile.get("name").and_then(RawConfigValue::token)
}

fn serialize_bytes<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let bits = (a << 16) | (b << 8) | c;
        output.push(TABLE[((bits >> 18) & 63) as usize] as char);
        output.push(TABLE[((bits >> 12) & 63) as usize] as char);
        output.push(if chunk.len() > 1 {
            TABLE[((bits >> 6) & 63) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[(bits & 63) as usize] as char
        } else {
            '='
        });
    }
    serializer.serialize_str(&output)
}
