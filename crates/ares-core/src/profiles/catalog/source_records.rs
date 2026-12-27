mod cache;
mod preset_type;
mod resolved;
mod user;

use serde::{Deserialize, de::value::MapDeserializer};

use super::{
    Catalog, ProfileDocument, Record, Scope, VendorInput, fold_inherited_from, invalid,
    last_wins_object,
};
use crate::{ProfileKind, SliceError, SourceIdentity, project::raw_settings::ProjectSettingsRaw};

/// Loaded collection configs and host identities, separate from external file inputs.
/// Identities are never part of the vendor JSON transport.
pub struct LoadedPresetSources {
    catalog: Catalog,
    bindings: Vec<(usize, SourceIdentity)>,
    loaded: Vec<SourceRecord>,
}

#[derive(Clone)]
pub(super) struct SourceRecord {
    pub(super) record: Record,
    // Resolved parent config of a loaded user preset, used for the CLI diff columns.
    pub(super) parent: Option<ProjectSettingsRaw>,
}

impl LoadedPresetSources {
    pub fn new() -> Self {
        Self {
            catalog: Catalog::empty(),
            bindings: Vec::new(),
            loaded: Vec::new(),
        }
    }

    /// A canonical config already admitted by the host's loaded user collection.
    pub fn add_loaded(&mut self, json: &str, identity: &SourceIdentity) -> Result<(), SliceError> {
        let document: ProfileDocument =
            serde_json::from_str(json).map_err(|error| invalid(error.to_string()))?;
        self.loaded.push(SourceRecord {
            record: Record {
                kind: ProfileKind::parse(&document.kind)?,
                scope: Scope::User,
                document,
                source_identity: Some(identity.clone()),
                direct: true,
                vendor_parent: None,
            },
            parent: None,
        });
        Ok(())
    }

    pub fn mark_source_manifest(&mut self, identity: &SourceIdentity) {
        self.catalog.mark_source_manifest(identity);
    }

    /// `OrcaSlicer.cpp:2084-2135`: absorb resolved user records from an isolated
    /// `--datadir` bundle without merging its vendor catalog into the system resolver.
    pub fn extend_loaded(&mut self, other: Self) {
        self.loaded.extend(other.loaded);
    }

    /// `Preset.cpp:2032–2115`: resolve one directory against previously loaded collections.
    pub fn add_user_collection(
        &mut self,
        entries: &[(String, String, SourceIdentity)],
    ) -> Result<(), SliceError> {
        let mut parsed = Vec::with_capacity(entries.len());
        for (collection_name, json, identity) in entries {
            let document: ProfileDocument =
                serde_json::from_str(json).map_err(|error| invalid(error.to_string()))?;
            let kind = ProfileKind::parse(&document.kind)?;
            parsed.push((collection_name.as_str(), kind, document, identity));
        }
        self.push_user_documents(parsed)
    }

    /// `Preset.cpp:2032–2115`: load a user directory for the given preset kind.
    /// Non-object or malformed files are ignored like upstream's loader.
    pub fn add_user_directory(
        &mut self,
        kind: ProfileKind,
        entries: &[(String, String, SourceIdentity)],
    ) -> Result<(), SliceError> {
        #[derive(Deserialize)]
        struct RawUserDocument {
            #[serde(default)]
            name: Option<String>,
            #[serde(default)]
            inherits: Option<String>,
            #[serde(default)]
            instantiation: Option<String>,
            #[serde(
                rename = "include",
                default,
                deserialize_with = "super::document::deserialize_includes"
            )]
            includes: Vec<String>,
            #[serde(rename = "type", default)]
            _ignored_type: serde::de::IgnoredAny,
            #[serde(flatten)]
            fields:
                std::collections::BTreeMap<String, crate::project::raw_settings::RawConfigValue>,
        }
        let kind_str = match kind {
            ProfileKind::Machine => "machine",
            ProfileKind::Process => "process",
            ProfileKind::Filament => "filament",
        };
        let mut parsed = Vec::with_capacity(entries.len());
        for (collection_name, json, identity) in entries {
            let Ok(mut fields) = last_wins_object(json) else {
                continue;
            };
            fold_inherited_from(&mut fields);
            let Ok(raw) = RawUserDocument::deserialize(
                MapDeserializer::<_, serde_json::Error>::new(fields.into_iter()),
            ) else {
                continue;
            };
            let name = raw.name.unwrap_or_else(|| collection_name.clone());
            let mut fields = raw.fields;
            if crate::options::json_deserialize::decode_document_scalar_strings(&mut fields)
                .is_err()
            {
                continue;
            }
            // Preset.cpp:1935 loads user presets with EnableSilent substitutions.
            let _ =
                crate::options::json_deserialize::normalize_unknown_wire_substitutions(&mut fields);
            if crate::options::json_deserialize::validate_preset_values(&fields).is_err() {
                continue;
            }
            let document = ProfileDocument {
                kind: kind_str.to_owned(),
                name,
                inherits: raw.inherits,
                instantiation: raw.instantiation,
                includes: raw.includes,
                preserve_default_thumbnails: false,
                source_label: String::new(),
                fields,
            };
            parsed.push((collection_name.as_str(), kind, document, identity));
        }
        self.push_user_documents(parsed)
    }

    fn push_user_documents(
        &mut self,
        entries: Vec<(&str, ProfileKind, ProfileDocument, &SourceIdentity)>,
    ) -> Result<(), SliceError> {
        let mut documents = Vec::with_capacity(entries.len());
        for (collection_name, kind, mut document, identity) in entries {
            let authored_name = std::mem::replace(&mut document.name, collection_name.to_owned());
            if !user::valid_version(&document) {
                continue;
            }
            if self
                .catalog
                .index
                .contains_key(&(Scope::User, kind, document.name.clone()))
                || self
                    .catalog
                    .selectable
                    .contains_key(&(kind, document.name.clone()))
            {
                continue;
            }
            let mut record = Record {
                scope: Scope::User,
                kind,
                document,
                source_identity: Some(identity.clone()),
                direct: false,
                vendor_parent: None,
            };
            let inherits = record
                .document
                .inherits
                .as_deref()
                .filter(|name| !name.is_empty());
            let parent =
                inherits.and_then(|name| user::parent_position(&self.catalog, &record, name));
            if inherits.is_some() && parent.is_none() {
                continue;
            }
            if let Some(parent_name) = parent.map(|position| &self.catalog.document(position).name)
                && inherits != Some(parent_name.as_str())
            {
                record.document.inherits = Some(parent_name.clone());
            }
            documents.push((record, authored_name, parent));
        }
        for (record, _, _) in &documents {
            self.catalog.push_import(record.document.clone())?;
        }
        for (mut record, authored_name, inherited_parent) in documents {
            let position =
                self.catalog.index[&(Scope::User, record.kind, record.document.name.clone())];
            let raw = resolved_fields(&self.catalog, position, record.kind)?;
            record.document.fields = raw.into_entries();
            record.document.preserve_default_thumbnails =
                keeps_default_thumbnails(record.kind, &self.catalog.resolved_layers(position)?);
            record.document.name = authored_name;
            record.direct = true;
            let parent = inherited_parent
                .map(|position| resolved_fields(&self.catalog, position, record.kind))
                .transpose()?;
            self.loaded.push(SourceRecord { record, parent });
        }
        Ok(())
    }

    /// Manifest entries bind by their manifest locator, not external preset names.
    /// Admission later compares only kind and identity (`PresetBundle.cpp:582–600`).
    pub fn add_vendor(
        &mut self,
        json: &str,
        identities: &[(String, SourceIdentity)],
    ) -> Result<(), SliceError> {
        let vendor: VendorInput =
            serde_json::from_str(json).map_err(|error| invalid(error.to_string()))?;
        let identity_map: std::collections::BTreeMap<&str, &SourceIdentity> = identities
            .iter()
            .map(|(path, identity)| (path.as_str(), identity))
            .collect();
        self.push_vendor_input(vendor, &identity_map)
    }

    /// Adds one vendor from its parsed manifest and raw `(sub_path, bytes, identity)`
    /// files directly, avoiding JSON envelope re-serialization.
    pub fn add_vendor_manifest<'a>(
        &mut self,
        manifest: super::VendorManifest,
        files: impl IntoIterator<Item = (&'a str, &'a [u8], SourceIdentity)>,
    ) -> Result<(), SliceError> {
        let raw_files: Vec<_> = files.into_iter().collect();
        let names = manifest.index.preset_row_names();
        // PresetBundle.cpp:3428-3475 parses vendor preset files in parallel.
        static NO_CANCEL: std::sync::LazyLock<crate::CancelToken> =
            std::sync::LazyLock::new(crate::CancelToken::new);
        let documents =
            crate::parallel::par_range_map_ordered_try(raw_files.len(), &NO_CANCEL, |index| {
                let (sub_path, bytes, _) = &raw_files[index];
                ProfileDocument::from_vendor_json(bytes, names.get(sub_path).copied())
                    .map_err(|error| invalid(error.to_string()))
            })?;
        let mut parsed = std::collections::BTreeMap::new();
        let mut owned_identities = Vec::with_capacity(raw_files.len());
        for ((sub_path, _, identity), document) in raw_files.into_iter().zip(documents) {
            let path = sub_path.to_owned();
            parsed.insert(path.clone(), document);
            owned_identities.push((path, identity));
        }
        let identity_map: std::collections::BTreeMap<&str, &SourceIdentity> = owned_identities
            .iter()
            .map(|(path, identity)| (path.as_str(), identity))
            .collect();
        let vendor = VendorInput {
            id: manifest.id,
            index: manifest.index,
            files: parsed,
        };
        super::filament_id_admission::validate_vendor_filament_ids(&self.catalog, &vendor)?;
        self.push_vendor_input(vendor, &identity_map)
    }

    fn push_vendor_input(
        &mut self,
        vendor: VendorInput,
        identities: &std::collections::BTreeMap<&str, &SourceIdentity>,
    ) -> Result<(), SliceError> {
        let scope = Scope::Vendor(self.catalog.vendor_names.len());
        let entries = [
            (ProfileKind::Machine, &vendor.index.machine_list),
            (ProfileKind::Process, &vendor.index.process_list),
            (ProfileKind::Filament, &vendor.index.filament_list),
        ]
        .into_iter()
        .flat_map(|(kind, entries)| entries.iter().map(move |entry| (kind, entry)));
        let mut bindings = Vec::new();
        for (kind, entry) in entries {
            let document = vendor.files.get(&entry.sub_path).ok_or_else(|| {
                invalid(format!("missing vendor profile file {}", entry.sub_path))
            })?;
            if document.instantiation.as_deref() == Some("false") {
                continue;
            }
            if let Some(&identity) = identities.get(entry.sub_path.as_str()) {
                bindings.push((kind, document.name.clone(), identity.clone()));
            }
        }
        self.catalog.push_vendor(vendor)?;
        for (kind, name, identity) in bindings {
            let position = self.catalog.index[&(scope, kind, name)];
            self.bindings.push((position, identity));
        }
        Ok(())
    }

    /// PresetBundle.cpp:556-650 (`resolve_preset_config`): populate loaded user records
    /// and resolve only the vendor bindings matching `requested` identities (in parallel
    /// when multiple bindings match, preserving manifest order and ambiguity detection).
    pub(in crate::profiles) fn populate_for(
        &self,
        target: &mut Catalog,
        requested: &[&SourceIdentity],
    ) -> Result<(), SliceError> {
        target.source_records.extend(self.loaded.iter().cloned());
        target
            .manifest_sources
            .extend(self.catalog.manifest_sources.iter().cloned());
        let matched: Vec<&(usize, SourceIdentity)> = self
            .bindings
            .iter()
            .filter(|(_, identity)| requested.contains(&identity))
            .collect();
        if matched.is_empty() {
            return Ok(());
        }
        static NO_CANCEL: std::sync::LazyLock<crate::CancelToken> =
            std::sync::LazyLock::new(crate::CancelToken::new);
        let documents =
            crate::parallel::par_range_map_ordered_try(matched.len(), &NO_CANCEL, |index| {
                resolved::binding_document(&self.catalog, matched[index].0)
            })?;
        for ((position, identity), document) in matched.into_iter().zip(documents) {
            let record = &self.catalog.records[*position];
            target.source_records.push(SourceRecord {
                record: Record {
                    scope: record.scope,
                    kind: record.kind,
                    document,
                    source_identity: Some(identity.clone()),
                    direct: true,
                    vendor_parent: None,
                },
                parent: None,
            });
        }
        Ok(())
    }
}

// PrintConfig.cpp:10046-10073 rewrites only an authored value; the default keeps its spelling.
pub(super) fn keeps_default_thumbnails(
    kind: ProfileKind,
    layers: &[std::borrow::Cow<'_, ProfileDocument>],
) -> bool {
    kind == ProfileKind::Machine
        && !layers
            .iter()
            .any(|layer| layer.fields.contains_key("thumbnails"))
}

fn resolved_fields(
    catalog: &Catalog,
    position: usize,
    kind: ProfileKind,
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::project_refresh::default_preset_fields(kind)?);
    for layer in catalog.resolved_layers(position)? {
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        authored.handle_legacy();
        super::super::preset_normalization::replace_nil_from_defaults(&mut authored, &raw)?;
        raw.extend_raw(&authored);
        super::super::preset_normalization::extend_default_config_length(&mut raw)?;
    }
    if kind == ProfileKind::Machine {
        super::super::preset_normalization::normalize_machine(&mut raw)?;
    }
    let default_keys = super::super::project_refresh::default_preset_fields_ref(kind)?;
    let invalid: Vec<String> = raw
        .entries()
        .filter(|(key, _)| {
            crate::option_definition(key).is_some() && !default_keys.contains_key(*key)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in invalid {
        raw.remove(&key);
    }
    Ok(raw)
}

impl Default for LoadedPresetSources {
    fn default() -> Self {
        Self::new()
    }
}
