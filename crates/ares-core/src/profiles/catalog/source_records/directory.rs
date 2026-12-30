use serde::{Deserialize, de::value::MapDeserializer};

use super::{
    LoadedPresetSources, Scope, SourceRecord, invalid, keeps_default_thumbnails, resolved_fields,
    user,
};
use crate::{
    ProfileKind, SliceError, SourceIdentity,
    profiles::catalog::{ProfileDocument, Record, fold_inherited_from, last_wins_object},
};

impl LoadedPresetSources {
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
                deserialize_with = "crate::profiles::catalog::document::deserialize_includes"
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
            let Ok(sanitized) = crate::profiles::sanitize_preset_document(json) else {
                continue;
            };
            if sanitized.root_non_object {
                continue;
            }
            let Ok(mut fields) = last_wins_object(&sanitized.json) else {
                continue;
            };
            fold_inherited_from(&mut fields);
            let Ok(raw) = RawUserDocument::deserialize(
                MapDeserializer::<_, serde_json::Error>::new(fields.into_iter()),
            ) else {
                continue;
            };
            let name = raw.name.unwrap_or_else(|| collection_name.clone());
            let fields = raw.fields;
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
                legacy_normalized: false,
                source_label: String::new(),
                from_bundle: false,
                fields,
            };
            parsed.push((collection_name.as_str(), kind, document, identity));
        }
        self.push_user_documents(parsed)
    }

    fn push_user_documents(
        &mut self,
        mut entries: Vec<(&str, ProfileKind, ProfileDocument, &SourceIdentity)>,
    ) -> Result<(), SliceError> {
        // `Preset.cpp:2070-2073` (v2.5.5): directory enumeration order is not name order.
        entries.sort_by(|left, right| left.0.cmp(right.0));
        let mut pending = Vec::with_capacity(entries.len());
        for (collection_name, kind, mut document, identity) in entries {
            let authored_name = std::mem::replace(&mut document.name, collection_name.to_owned());
            if !user::valid_version(&document) {
                continue;
            }
            pending.push((kind, document, (*identity).clone(), authored_name));
        }
        // `Preset.cpp:2075-2122` (v2.5.5): a pass resolves against previously published presets.
        // A child whose sibling parent is still pending is retried after the pass is published;
        // a pass that resolves nothing leaves only genuinely missing parents, which are skipped.
        while !pending.is_empty() {
            let mut resolved = Vec::with_capacity(pending.len());
            let mut deferred = Vec::with_capacity(pending.len());
            self.resolve_pending_pass(pending, &mut resolved, &mut deferred)?;
            if resolved.is_empty() {
                break;
            }
            for (record, _, _) in &resolved {
                self.catalog.push_import(record.document.clone())?;
            }
            for (mut record, authored_name, inherited_parent) in resolved {
                let position =
                    self.catalog.index[&(Scope::User, record.kind, record.document.name.clone())];
                let mut raw = resolved_fields(&self.catalog, position, record.kind)?;
                complete_inherited_machine_variants(
                    &mut raw,
                    record.kind,
                    record.document.inherits.as_deref(),
                )?;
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
            pending = deferred;
        }
        Ok(())
    }

    fn resolve_pending_pass(
        &self,
        pending: Vec<(ProfileKind, ProfileDocument, SourceIdentity, String)>,
        resolved: &mut Vec<(Record, String, Option<usize>)>,
        deferred: &mut Vec<(ProfileKind, ProfileDocument, SourceIdentity, String)>,
    ) -> Result<(), SliceError> {
        for (kind, document, identity, authored_name) in pending {
            match self.resolve_pending_user(kind, document, identity, authored_name)? {
                PendingUser::Skip => {}
                PendingUser::Defer(kind, document, identity, authored_name) => {
                    deferred.push((kind, document, identity, authored_name));
                }
                PendingUser::Resolve(record, authored_name, parent) => {
                    resolved.push((record, authored_name, parent));
                }
            }
        }
        Ok(())
    }

    fn resolve_pending_user(
        &self,
        kind: ProfileKind,
        document: ProfileDocument,
        identity: SourceIdentity,
        authored_name: String,
    ) -> Result<PendingUser, SliceError> {
        if self.user_published(kind, &document.name) {
            return Ok(PendingUser::Skip);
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
        let parent = inherits.and_then(|name| user::parent_position(&self.catalog, &record, name));
        if inherits.is_some() && parent.is_none() {
            return Ok(PendingUser::Defer(
                kind,
                record.document,
                identity,
                authored_name,
            ));
        }
        apply_parent_name(&self.catalog, &mut record, parent);
        Ok(PendingUser::Resolve(record, authored_name, parent))
    }

    fn user_published(&self, kind: ProfileKind, name: &str) -> bool {
        self.catalog
            .index
            .contains_key(&(Scope::User, kind, name.to_owned()))
            || self
                .catalog
                .selectable
                .contains_key(&(kind, name.to_owned()))
    }
}

enum PendingUser {
    Skip,
    Defer(ProfileKind, ProfileDocument, SourceIdentity, String),
    Resolve(Record, String, Option<usize>),
}

fn apply_parent_name(catalog: &super::Catalog, record: &mut Record, parent: Option<usize>) {
    let Some(parent_name) = parent.map(|position| catalog.document(position).name.clone()) else {
        return;
    };
    if record.document.inherits.as_deref() != Some(parent_name.as_str()) {
        record.document.inherits = Some(parent_name);
    }
}

fn complete_inherited_machine_variants(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    kind: ProfileKind,
    inherits: Option<&str>,
) -> Result<(), SliceError> {
    if kind == ProfileKind::Machine && inherits.is_some_and(|name| !name.is_empty()) {
        super::super::super::preset_normalization::complete_machine_variants(raw, true)?;
    }
    Ok(())
}
