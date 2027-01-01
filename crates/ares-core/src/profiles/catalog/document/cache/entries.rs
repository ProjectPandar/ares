use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::super::{ProfileDocument, VendorEntry};
use super::{Dictionary, Reader, values};

pub(super) struct CachedEntry {
    name: String,
    sub_path: String,
    fields: BTreeMap<String, RawConfigValue>,
    inherits: String,
    includes: Vec<String>,
    description: String,
    instantiation: String,
    setting_id: String,
    filament_id: String,
    renamed_from: Vec<String>,
}

fn read_entry(r: &mut Reader, dict: &Dictionary) -> Result<CachedEntry, SliceError> {
    let name = r.string()?;
    let sub_path = r.string()?;
    let fields = values::decode_config(r, dict)?;
    let inherits = r.string()?;
    let includes = r.vector(|r| r.string())?;
    let description = r.string()?;
    let instantiation = r.string()?;
    let setting_id = r.string()?;
    let filament_id = r.string()?;
    let renamed_from = r.vector(|r| r.string())?;
    Ok(CachedEntry {
        name,
        sub_path,
        fields,
        inherits,
        includes,
        description,
        instantiation,
        setting_id,
        filament_id,
        renamed_from,
    })
}

pub(super) fn read_entries(
    r: &mut Reader,
    dict: &Dictionary,
) -> Result<Vec<CachedEntry>, SliceError> {
    let count = r.u32()? as usize;
    if count > r.remaining() {
        return Err(super::invalid("preset cache entry count out of bounds"));
    }
    let mut entries = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        entries.push(read_entry(r, dict)?);
    }
    Ok(entries)
}

pub(super) fn add_entries(
    entries: Vec<CachedEntry>,
    kind: &str,
    list: &mut Vec<VendorEntry>,
    files: &mut BTreeMap<String, ProfileDocument>,
) {
    for entry in entries {
        let mut fields = entry.fields;
        if !entry.description.is_empty() {
            fields.insert(
                "description".into(),
                RawConfigValue::Text(entry.description),
            );
        }
        if !entry.setting_id.is_empty() {
            fields.insert("setting_id".into(), RawConfigValue::Text(entry.setting_id));
        }
        if !entry.filament_id.is_empty() {
            fields.insert(
                "filament_id".into(),
                RawConfigValue::Text(entry.filament_id),
            );
        }
        if !entry.renamed_from.is_empty() {
            let value = if entry.renamed_from.len() == 1 {
                RawConfigValue::Text(entry.renamed_from.into_iter().next().unwrap())
            } else {
                RawConfigValue::List(
                    entry
                        .renamed_from
                        .into_iter()
                        .map(RawConfigValue::Text)
                        .collect(),
                )
            };
            fields.insert("renamed_from".into(), value);
        }
        let document = ProfileDocument {
            kind: kind.to_owned(),
            name: entry.name.clone(),
            inherits: (!entry.inherits.is_empty()).then_some(entry.inherits),
            instantiation: (!entry.instantiation.is_empty()).then_some(entry.instantiation),
            includes: entry.includes,
            preserve_default_thumbnails: false,
            legacy_normalized: false,
            source_label: String::new(),
            from_bundle: false,
            complete: false,
            fields,
        };
        files.insert(entry.sub_path.clone(), document);
        list.push(VendorEntry {
            sub_path: entry.sub_path,
            metadata: BTreeMap::from([(
                String::from("name"),
                serde_json::Value::String(entry.name),
            )]),
        });
    }
}
