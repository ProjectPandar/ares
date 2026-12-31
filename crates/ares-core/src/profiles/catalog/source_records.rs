mod cache;
mod directory;
mod preset_type;
mod resolved;
mod user;
pub(in crate::profiles) use user::generic_library_name;

use super::{Catalog, ProfileDocument, Record, Scope, VendorInput, invalid};
use crate::{ProfileKind, SliceError, SourceIdentity, project::raw_settings::ProjectSettingsRaw};

/// Loaded collection configs and host identities, separate from external file inputs.
/// Identities are never part of the vendor JSON transport.
pub struct LoadedPresetSources {
    catalog: Catalog,
    bindings: Vec<(usize, SourceIdentity)>,
    loaded: Vec<SourceRecord>,
    model_ids: std::collections::BTreeMap<String, String>,
    data_bundle: Option<Box<LoadedPresetSources>>,
}

#[derive(Clone)]
pub(super) struct SourceRecord {
    pub(super) record: Record,
    // Resolved parent config of a loaded user preset, used for the CLI diff columns.
    pub(super) parent: Option<ProjectSettingsRaw>,
}

impl LoadedPresetSources {
    /// The data-folder printer preset with this name, resolved like
    /// `PresetBundle::printers.find_preset2(name, true)` (`Preset.cpp:1147`).
    pub(crate) fn printer_preset(&self, name: &str) -> Option<ProjectSettingsRaw> {
        let bundle = self.data_bundle.as_deref()?;
        if let Some(source) = bundle.loaded.iter().find(|source| {
            source.record.kind == ProfileKind::Machine && source.record.document.name == name
        }) {
            let mut raw = ProjectSettingsRaw::default();
            raw.extend(source.record.document.fields.clone());
            return Some(raw);
        }
        let position = bundle.catalog.records.iter().position(|record| {
            record.kind == ProfileKind::Machine && record.document.name == name
        })?;
        let document = resolved::binding_document(&bundle.catalog, position).ok()?;
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(document.fields);
        Some(raw)
    }

    fn own_model_id(&self, printer_model: &str) -> String {
        self.model_ids
            .get(printer_model)
            .cloned()
            .unwrap_or_else(|| self.catalog.model_id_for_printer_model(printer_model))
    }

    /// `Preset::get_current_printer_type` (`Preset.cpp:1030-1043`): the
    /// `model_id` of a vendor model loaded from the data-folder bundle.
    pub(crate) fn model_id_for_printer_model(&self, printer_model: &str) -> String {
        self.data_bundle
            .as_deref()
            .map_or_else(String::new, |bundle| bundle.own_model_id(printer_model))
    }
    pub fn new() -> Self {
        Self {
            catalog: Catalog::empty(),
            bindings: Vec::new(),
            loaded: Vec::new(),
            model_ids: std::collections::BTreeMap::new(),
            data_bundle: None,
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
                stored_document: None,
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
        self.loaded.extend(other.loaded.clone());
        self.data_bundle = Some(Box::new(other));
    }

    pub(crate) fn has_data_bundle(&self) -> bool {
        self.data_bundle.is_some()
    }

    pub(crate) fn builtin_model_id_for_printer_model(&self, printer_model: &str) -> String {
        self.catalog.model_id_for_printer_model(printer_model)
    }

    /// Data-folder vendor model ids without loading every preset file.
    pub fn set_bundle_model_ids(&mut self, model_ids: impl IntoIterator<Item = (String, String)>) {
        let mut bundle = LoadedPresetSources::new();
        for (name, model_id) in model_ids {
            bundle.model_ids.entry(name).or_insert(model_id);
        }
        self.data_bundle = Some(Box::new(bundle));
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
                    .map_err(invalid)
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
        let models: Vec<_> = vendor
            .index
            .machine_model_list
            .iter()
            .filter_map(|entry| {
                vendor
                    .files
                    .get(&entry.sub_path)
                    .and_then(|document| super::vendor_models::printer_model(entry, document))
            })
            .collect();
        self.catalog.push_vendor(vendor)?;
        for model in models {
            self.model_ids.insert(model.name, model.model_id);
        }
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
                    stored_document: None,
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

pub(in crate::profiles) fn resolved_fields(
    catalog: &Catalog,
    position: usize,
    kind: ProfileKind,
) -> Result<ProjectSettingsRaw, SliceError> {
    let layers = catalog.resolved_layers_with_scope(position)?;
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::project_refresh::default_preset_fields(kind)?);
    for (scope, layer) in layers {
        let inherited_user = scope == Scope::User
            && layer
                .inherits
                .as_deref()
                .is_some_and(|parent| !parent.is_empty());
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        authored.handle_legacy();
        authored
            .normalize_authored_preset_vectors()
            .map_err(SliceError::InvalidInput)?;
        if inherited_user {
            super::super::preset_merge::merge_inherited_preset(&mut raw, &authored, kind)?;
            if kind == ProfileKind::Machine {
                // Preset.cpp:355-371 pads inherited printer variant vectors and never truncates.
                super::super::preset_normalization::complete_machine_variants(&mut raw, true)?;
            }
            super::super::preset_normalization::normalize(&mut raw, kind)?;
            continue;
        }
        super::super::preset_normalization::replace_nil_from_defaults(&mut authored, &raw)?;
        raw.extend_raw(&authored);
        super::super::preset_normalization::extend_default_config_length(&mut raw)?;
        if kind == ProfileKind::Machine && layer.instantiation.as_deref() != Some("false") {
            super::super::preset_normalization::normalize_machine(&mut raw)?;
        }
    }
    super::super::preset_normalization::normalize(&mut raw, kind)?;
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
