//! Byte-oriented preset import: `PresetBundle.cpp:1304-1447`
//! (`import_presets` archive extraction) and `:1450-1549`
//! (`import_json_presets` per-record parsing). Temp folders, overwrite
//! prompts, `.info` persistence and bundle bookkeeping are upstream
//! filesystem/UI behavior and stay unported; the returned envelope keeps each
//! record's original option values and `inherits` without flattening.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::SliceError;
use crate::project::raw_settings::RawConfigValue;

mod assets;
mod current;
pub use assets::PrinterAssetFile;
pub(crate) use current::project_profile_bundle;

const BUNDLE_STRUCTURE_JSON: &str = "bundle_structure.json";

/// Import result serialized by the WASM adapter into the transport envelope
/// that `catalog_json.imports` consumes.
#[derive(Debug, Serialize)]
pub struct ParsedPresetBundle {
    profiles: Vec<BTreeMap<String, RawConfigValue>>,
    bundle: Option<BundleMetadata>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    printer_assets: BTreeMap<String, Vec<PrinterAssetFile>>,
    #[serde(skip)]
    raw_profiles: Vec<RawProfile>,
}

#[derive(Debug)]
struct RawProfile {
    entry: Option<String>,
    bytes: Vec<u8>,
}

impl ParsedPresetBundle {
    /// Validated `printer_asset` files keyed by the matching printer preset name.
    pub fn printer_assets(&self) -> &BTreeMap<String, Vec<PrinterAssetFile>> {
        &self.printer_assets
    }
}

/// `BundleMetadata::load_from_json` (`PresetBundle.cpp:5717-5750`): every
/// field is optional; absent `name` falls back to `bundle_id`, absent
/// `description` to `bundle_type` (backwards compatibility).
#[derive(Debug, Default, serde::Deserialize, Serialize)]
pub struct BundleMetadata {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    author: String,
    #[serde(default)]
    imported_time: i64,
    #[serde(default)]
    updated_time: i64,
}

impl BundleMetadata {
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Result of importing a batch of config files (`PresetBundle::import_presets`).
#[derive(Debug, Serialize)]
pub struct PresetImportResult {
    /// Number of imported config files/members (native `result.size()`).
    pub imported: usize,
    /// Successfully parsed bundles, aligned with `accepted`.
    pub bundles: Vec<ParsedPresetBundle>,
    /// Input indices of the accepted files.
    pub accepted: Vec<usize>,
}

/// `PresetBundle::import_presets` (`PresetBundle.cpp:2588-2790`) batch
/// admission: unreadable or invalid files are skipped, and only files that
/// produce a preset count toward the result dialog.
pub fn import_preset_files(files: &[(&str, &[u8])]) -> PresetImportResult {
    let mut result = PresetImportResult {
        imported: 0,
        bundles: Vec::new(),
        accepted: Vec::new(),
    };
    for (index, (filename, input)) in files.iter().enumerate() {
        let Ok(bundle) = parse_preset_bundle(input, filename) else {
            continue;
        };
        if bundle.profiles.is_empty() {
            continue;
        }
        result.imported += bundle.profiles.len();
        result.accepted.push(index);
        result.bundles.push(bundle);
    }
    result
}

/// Parse a preset JSON file or an `.orca_printer` / `.orca_filament` /
/// `.orca_bundle` / `.zip` archive into the typed import envelope.
pub fn parse_preset_bundle(
    input: impl AsRef<[u8]>,
    filename: &str,
) -> Result<ParsedPresetBundle, SliceError> {
    let input = input.as_ref();
    if input.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    let mut bundle = ParsedPresetBundle {
        profiles: Vec::new(),
        bundle: None,
        printer_assets: BTreeMap::new(),
        raw_profiles: Vec::new(),
    };
    if is_archive(input, filename) {
        import_archive(input, &mut bundle)?;
    } else {
        import_json(input, None, &mut bundle.profiles, &mut bundle.raw_profiles)?;
    }
    Ok(bundle)
}

/// Catalog-handle import path: the importer's normalized records converted
/// to catalog documents (the one-shot transport feeds the same records from
/// `ParsedPresetBundle`).
pub(super) struct ImportedDocument {
    pub(super) document: super::catalog::ProfileDocument,
    pub(super) stored_document: Vec<u8>,
}

pub(super) fn parse_import_documents(
    input: &[u8],
    filename: &str,
) -> Result<Vec<ImportedDocument>, SliceError> {
    let bundle = parse_preset_bundle(input, filename)?;
    let from_bundle = bundle.bundle.is_some();
    Ok(bundle
        .profiles
        .into_iter()
        .zip(bundle.raw_profiles)
        .map(|(mut fields, raw)| {
            let mut text = |key: &str| match fields.remove(key) {
                Some(RawConfigValue::Text(value)) => Some(value),
                _ => None,
            };
            let kind = text("type").unwrap_or_default();
            let name = text("name").unwrap_or_default();
            let inherits = text("inherits");
            let instantiation = text("instantiation");
            let complete = match fields.remove("complete") {
                Some(RawConfigValue::Flag(true)) => true,
                Some(RawConfigValue::Text(value)) => value == "true",
                _ => false,
            };
            let document = super::catalog::ProfileDocument {
                kind,
                name,
                inherits,
                instantiation,
                includes: Vec::new(),
                preserve_default_thumbnails: false,
                legacy_normalized: false,
                source_label: String::new(),
                from_bundle,
                complete,
                fields,
            };
            ImportedDocument {
                document,
                stored_document: raw.bytes,
            }
        })
        .collect())
}

fn is_archive(input: &[u8], filename: &str) -> bool {
    // PresetBundle.cpp:1320 dispatches on the extension; the byte API
    // additionally accepts ZIP magic so callers do not have to normalize
    // extensions.
    input.starts_with(b"PK\x03\x04")
        || [".orca_printer", ".orca_filament", ".orca_bundle", ".zip"]
            .iter()
            .any(|suffix| filename.to_lowercase().ends_with(suffix))
}

fn import_archive(input: &[u8], bundle: &mut ParsedPresetBundle) -> Result<(), SliceError> {
    let mut archive = ZipArchive::new(Cursor::new(input))
        .map_err(|error| invalid(format!("preset archive is malformed: {error}")))?;
    let entries: Vec<(usize, String, String)> = (0..archive.len())
        .filter_map(|index| {
            archive.by_index_raw(index).ok().map(|file| {
                let raw = file.name().to_owned();
                let normalized = assets::zip_slashes(&raw);
                (index, raw, normalized)
            })
        })
        .collect();
    let zip_names: BTreeSet<String> = entries
        .iter()
        .map(|(_, _, normalized)| normalized.clone())
        .collect();
    let mut manifest = None;
    for (index, raw, _) in &entries {
        let basename = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
        if basename == BUNDLE_STRUCTURE_JSON {
            let bytes = read_member(&mut archive, *index)?;
            bundle.bundle = Some(parse_bundle_metadata(&bytes)?);
            manifest = Some(bytes);
            break;
        }
    }
    let pending = manifest
        .as_deref()
        .map(|bytes| assets::pending_assets(bytes, &zip_names))
        .unwrap_or_default();
    let skip_names: BTreeSet<String> = pending.iter().map(|asset| asset.name.clone()).collect();
    for (index, raw, normalized) in &entries {
        if skip_names.contains(raw) || skip_names.contains(normalized) {
            continue;
        }
        let basename = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
        if basename == BUNDLE_STRUCTURE_JSON {
            continue;
        }
        // PresetBundle.cpp:1390-1406 feeds every non-structure member to the
        // JSON importer; only `.json` members carry preset records.
        if !basename.to_lowercase().ends_with(".json") {
            continue;
        }
        let bytes = read_member(&mut archive, *index)?;
        import_json(
            &bytes,
            Some(normalized),
            &mut bundle.profiles,
            &mut bundle.raw_profiles,
        )?;
    }
    attach_assets(&mut archive, bundle, pending);
    Ok(())
}

fn attach_assets(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    bundle: &mut ParsedPresetBundle,
    pending: Vec<assets::PendingAsset>,
) {
    for asset in pending {
        let Some(position) = bundle
            .raw_profiles
            .iter()
            .position(|raw| raw.entry.as_deref() == Some(asset.printer_key.as_str()))
        else {
            continue;
        };
        let profile = &bundle.profiles[position];
        if !assets::is_machine_profile(profile) {
            continue;
        }
        let Some(name) = assets::profile_name(profile) else {
            continue;
        };
        let Some(bytes) = assets::asset_bytes(archive, &asset.name) else {
            continue;
        };
        bundle
            .printer_assets
            .entry(name)
            .or_default()
            .push(PrinterAssetFile {
                option: asset.option,
                name: asset.name,
                bytes,
            });
    }
}

/// Bounded member expansion (`mz_zip_reader_extract_to_mem`-equivalent).
pub(super) fn read_member(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    index: usize,
) -> Result<Vec<u8>, SliceError> {
    let file = archive
        .by_index(index)
        .map_err(|error| invalid(format!("preset archive member is unreadable: {error}")))?;
    let limit = file.size().saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(format!("preset archive member failed to expand: {error}")))?;
    Ok(bytes)
}

pub fn parse_bundle_metadata(input: &[u8]) -> Result<BundleMetadata, SliceError> {
    fn present_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Some)
    }

    fn present_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        i64::deserialize(deserializer).map(Some)
    }

    fn present_string_list<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Vec::<String>::deserialize(deserializer).map(Some)
    }

    // Deserialize directly; the `name`/`description` fallbacks run after.
    #[derive(Default, serde::Deserialize)]
    struct Raw {
        #[serde(default, deserialize_with = "present_string")]
        id: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        name: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        bundle_id: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        version: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        description: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        bundle_type: Option<String>,
        #[serde(default, deserialize_with = "present_string")]
        author: Option<String>,
        #[serde(default, deserialize_with = "present_i64")]
        imported_time: Option<i64>,
        #[serde(default, deserialize_with = "present_i64")]
        updated_time: Option<i64>,
        #[serde(
            default,
            rename = "print_presets",
            deserialize_with = "present_string_list"
        )]
        print_presets: Option<Vec<String>>,
        #[serde(
            default,
            rename = "filament_presets",
            deserialize_with = "present_string_list"
        )]
        filament_presets: Option<Vec<String>>,
        #[serde(
            default,
            rename = "printer_presets",
            deserialize_with = "present_string_list"
        )]
        printer_presets: Option<Vec<String>>,
    }
    let raw: Raw = serde_json::from_slice(super::without_utf8_bom(input))
        .map_err(|error| invalid_json("bundle metadata", error))?;
    let _ = (
        &raw.print_presets,
        &raw.filament_presets,
        &raw.printer_presets,
    );
    Ok(BundleMetadata {
        id: raw.id.unwrap_or_default(),
        name: raw.name.or(raw.bundle_id).unwrap_or_default(),
        version: raw.version.unwrap_or_default(),
        description: raw.description.or(raw.bundle_type).unwrap_or_default(),
        author: raw.author.unwrap_or_default(),
        imported_time: raw.imported_time.unwrap_or_default(),
        updated_time: raw.updated_time.unwrap_or_default(),
    })
}

/// `import_json_presets` (`PresetBundle.cpp:1450-1549`) reduced to the
/// byte-oriented contract: parse one record, derive its kind from the
/// settings-ID keys (`:1469-1482`), keep its `inherits` reference, and skip
/// records without a parseable `version` or any settings-ID (`:1466-1483`).
fn import_json(
    input: &[u8],
    entry: Option<&str>,
    profiles: &mut Vec<BTreeMap<String, RawConfigValue>>,
    raw_profiles: &mut Vec<RawProfile>,
) -> Result<(), SliceError> {
    let mut object: BTreeMap<String, RawConfigValue> =
        serde_json::from_slice(super::without_utf8_bom(input))
            .map_err(|error| invalid_json("preset", error))?;
    let version = object.get("version").and_then(raw_text).unwrap_or_default();
    if version.is_empty() {
        // Upstream `Semver::parse` failure skips the record.
        return Ok(());
    }
    let kind = if object.contains_key("printer_settings_id") {
        Some("machine")
    } else if object.contains_key("print_settings_id") {
        Some("process")
    } else if object.contains_key("filament_settings_id") {
        Some("filament")
    } else {
        object
            .get("type")
            .and_then(raw_text)
            .filter(|kind| matches!(*kind, "machine" | "process" | "filament"))
    };
    let Some(kind) = kind else {
        // PresetBundle.cpp:1479-1483: unknown preset type, not loaded.
        return Ok(());
    };
    if !object.contains_key("type") {
        object.insert("type".to_owned(), RawConfigValue::Text(kind.to_owned()));
    }
    profiles.push(object);
    raw_profiles.push(RawProfile {
        entry: entry.map(str::to_owned),
        bytes: input.to_vec(),
    });
    Ok(())
}

fn raw_text(value: &RawConfigValue) -> Option<&str> {
    match value {
        RawConfigValue::Text(text) => Some(text),
        _ => None,
    }
}

fn invalid_json(context: &str, error: serde_json::Error) -> SliceError {
    invalid(format!("invalid {context} JSON: {error}"))
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}
