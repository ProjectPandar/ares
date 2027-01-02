//! PresetBundle loading: vendor/import insertion and scope index
//! building (`PresetCollection::load_presets`, `import_json_presets`).

mod json_split;
mod variants;
use variants::normalize_loaded_filament_variants;

use super::ProfileDocument;
use super::document::CatalogInput;
use super::{Catalog, Record, Scope, invalid, invalid_json};
use crate::profiles::ProfileKind;
use std::collections::{BTreeMap, btree_map::Entry};

use crate::{
    PresetAdmissionError, PresetAdmissionReason, SliceError,
    profiles::SourceIdentity,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(super) fn kind_name(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Machine => "machine",
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
    }
}

fn append_imports(base: &Catalog, packages: &[&str]) -> Result<Catalog, SliceError> {
    let mut catalog = base.clone();
    for package_json in packages {
        let package: super::document::ImportedProfiles =
            serde_json::from_str(package_json).map_err(invalid_json)?;
        let from_bundle = package.bundle.is_some();
        for mut document in package.profiles {
            document.from_bundle = from_bundle;
            catalog.push_import(document, None)?;
        }
    }
    Ok(catalog)
}

impl Catalog {
    /// A document without a type was probed as `kind`; its config always comes from the
    /// collection (`OrcaSlicer.cpp:2121-2123`).
    pub(in crate::profiles) fn admit_document(
        &self,
        kind: ProfileKind,
        document: ProfileDocument,
        source: &str,
        source_identity: Option<&SourceIdentity>,
    ) -> Result<(ProfileDocument, Option<&ProjectSettingsRaw>), SliceError> {
        if !document.kind.is_empty() && document.inherits.as_deref().is_none_or(str::is_empty) {
            return Ok((document, None));
        }
        let Some(source_identity) = source_identity else {
            return Err(SliceError::PresetAdmission(PresetAdmissionError {
                kind: kind_name(kind).to_owned(),
                source: source.to_owned(),
                reason: PresetAdmissionReason::NotFound,
            }));
        };
        let mut matches = self.source_records.iter().filter(|source| {
            let record = &source.record;
            record.kind == kind
                && record.source_identity.as_ref() == Some(source_identity)
                && (matches!(record.scope, Scope::Vendor(_))
                    || document
                        .fields
                        .get("from")
                        .and_then(|value| value.token())
                        .as_deref()
                        != Some("system"))
        });
        let Some(admitted) = matches.next() else {
            let reason = if self.manifest_sources.contains(source_identity) {
                PresetAdmissionReason::SourceNotInstantiated
            } else {
                PresetAdmissionReason::NotFound
            };
            return Err(SliceError::PresetAdmission(PresetAdmissionError {
                kind: kind_name(kind).to_owned(),
                source: source.to_owned(),
                reason,
            }));
        };
        if matches.next().is_some() {
            return Err(SliceError::PresetAdmission(PresetAdmissionError {
                kind: kind_name(kind).to_owned(),
                source: source.to_owned(),
                reason: PresetAdmissionReason::Ambiguous,
            }));
        }
        // PresetBundle.cpp:581–605 replaces the config, not the CLI's type.
        let mut resolved = admitted.record.document.clone();
        resolved.kind = kind_name(kind).to_owned();
        if matches!(admitted.record.scope, Scope::Vendor(_)) {
            // PresetBundle.cpp:8769 keeps a vendor preset's parent out of its config:
            // the CLI reads an empty name there (`OrcaSlicer.cpp:2339`).
            resolved.inherits = None;
        }
        Ok((resolved, admitted.parent.as_ref()))
    }

    /// Extends a parsed catalog with the package imports appended to a catalog
    /// text whose vendor section is the same and whose old imports are an
    /// unchanged prefix of the new ones.
    pub(in crate::profiles) fn with_added_imports(
        old_json: &str,
        new_json: &str,
        base: &Catalog,
    ) -> Option<Result<Self, SliceError>> {
        let (old_vendors, old_imports) = json_split::split_top_level_catalog_json(old_json)?;
        let (new_vendors, new_imports) = json_split::split_top_level_catalog_json(new_json)?;
        if old_vendors != new_vendors {
            return None;
        }
        let old_packages = json_split::split_object_array(old_imports)?;
        let new_packages = json_split::split_object_array(new_imports)?;
        if new_packages.len() < old_packages.len()
            || new_packages[..old_packages.len()] != old_packages[..]
        {
            return None;
        }
        Some(append_imports(base, &new_packages[old_packages.len()..]))
    }

    pub(in crate::profiles) fn from_json(input: &str) -> Result<Self, SliceError> {
        let input = input.strip_prefix('\u{feff}').unwrap_or(input);
        let (mut vendors, imports) = if let Some((vendor_slices, imports_slice)) =
            json_split::split_top_level_catalog_json(input)
            && vendor_slices.len() > 1
        {
            static NO_CANCEL: std::sync::LazyLock<crate::CancelToken> =
                std::sync::LazyLock::new(crate::CancelToken::new);
            let vendors = crate::parallel::par_map_try(vendor_slices, &NO_CANCEL, |slice| {
                serde_json::from_str::<super::VendorInput>(slice).map_err(invalid_json)
            })?;
            let imports: Vec<super::document::ImportedProfiles> =
                serde_json::from_str(imports_slice).map_err(invalid_json)?;
            (vendors, imports)
        } else {
            let parsed: CatalogInput = serde_json::from_str(input).map_err(invalid_json)?;
            (parsed.vendors, parsed.imports)
        };
        // PresetBundle.cpp:3450–3474 installs the base bundle before dependent vendors.
        vendors
            .sort_by_key(|vendor| vendor.id != crate::profiles::compatible::ORCA_FILAMENT_LIBRARY);
        let mut catalog = Self::empty();
        for vendor in vendors {
            catalog.push_vendor(vendor)?;
        }
        for package in imports {
            let from_bundle = package.bundle.is_some();
            for mut document in package.profiles {
                document.from_bundle = from_bundle;
                catalog.push_document(Scope::User, document, None)?;
            }
        }
        Ok(catalog)
    }

    pub(in crate::profiles) fn empty() -> Self {
        Self {
            records: super::defaults::records(),
            source_records: Vec::new(),
            index: BTreeMap::new(),
            selectable: BTreeMap::new(),
            selectable_order: std::sync::OnceLock::new(),
            system_overrides: BTreeMap::new(),
            vendor_names: Vec::new(),
            vendor_ids: Vec::new(),
            vendor_versions: Vec::new(),
            vendor_models: Vec::new(),
            installed_printers: None,
            direct_imports: false,
            manifest_sources: Vec::new(),
            cache: super::CatalogCache::default(),
        }
    }

    /// Marks this imports-only catalog as the `--load-settings` entry:
    /// every record composes as its own single chain (the sparse typed-file
    /// resolver bypass at `OrcaSlicer.cpp:2121-2123`).
    pub(in crate::profiles) fn enable_direct_imports(&mut self) {
        self.direct_imports = true;
    }

    pub(in crate::profiles) fn mark_source_manifest(&mut self, identity: &SourceIdentity) {
        if !self.manifest_sources.contains(identity) {
            self.manifest_sources.push(identity.clone());
        }
    }

    pub(in crate::profiles) fn remove_user_preset(
        &mut self,
        kind: ProfileKind,
        name: &str,
    ) -> Result<bool, SliceError> {
        let Some(position) = self.records.iter().position(|record| {
            record.scope == Scope::User && record.kind == kind && record.document.name == name
        }) else {
            return Ok(false);
        };
        self.records.remove(position);
        for record in &mut self.records {
            let Some(parent) = record.vendor_parent.as_mut() else {
                continue;
            };
            if *parent == position {
                record.vendor_parent = None;
                continue;
            }
            if *parent > position {
                *parent -= 1;
            }
        }
        self.index.retain(|_, value| shift_index(value, position));
        self.selectable
            .retain(|_, value| shift_index(value, position));
        self.catalog_changed();
        Ok(true)
    }

    pub(in crate::profiles) fn replace_user_preset(
        &mut self,
        document: ProfileDocument,
        stored_document: Option<Vec<u8>>,
    ) -> Result<(), SliceError> {
        let kind = ProfileKind::parse(&document.kind)?;
        let name = document.name.clone();
        if let Some((system, _, _)) = self.existing_preset(kind, &name, None)
            && system
        {
            return Err(invalid(format!(
                "Preset {name:?} is a system preset and cannot be replaced"
            )));
        }
        self.remove_user_preset(kind, &name)?;
        self.push_import(document, stored_document)
    }

    /// `PresetBundle::import_json_presets` holding semantics: imports join
    /// the user scope.
    pub(in crate::profiles) fn push_import(
        &mut self,
        document: ProfileDocument,
        stored_document: Option<Vec<u8>>,
    ) -> Result<(), SliceError> {
        let kind = ProfileKind::parse(&document.kind)?;
        let key = (kind, document.name.clone());
        self.insert_with_document(Scope::User, key, document, (None, stored_document))?;
        self.catalog_changed();
        Ok(())
    }

    pub(in crate::profiles) fn push_import_with_identity(
        &mut self,
        mut document: ProfileDocument,
        source_identity: Option<&SourceIdentity>,
        label: &str,
    ) -> Result<(), SliceError> {
        document.source_label = label.to_owned();
        let kind = ProfileKind::parse(&document.kind)?;
        self.insert(
            Scope::User,
            (kind, document.name.clone()),
            document,
            source_identity.cloned(),
        )?;
        self.catalog_changed();
        Ok(())
    }

    pub(in crate::profiles) fn push_filament_slot(
        &mut self,
        mut document: ProfileDocument,
        slot: usize,
        source_identity: Option<&SourceIdentity>,
        label: &str,
    ) -> Result<String, SliceError> {
        document.source_label = label.to_owned();
        normalize_loaded_filament_variants(&mut document.fields)?;
        // CLI file slots own configs independently; authored preset names stay metadata.
        let key = slot.to_string();
        self.insert_with_document(
            Scope::User,
            (ProfileKind::Filament, key.clone()),
            document,
            (source_identity.cloned(), None),
        )?;
        self.catalog_changed();
        Ok(key)
    }

    fn push_document(
        &mut self,
        scope: Scope,
        document: ProfileDocument,
        source_identity: Option<SourceIdentity>,
    ) -> Result<(), SliceError> {
        let kind = ProfileKind::parse(&document.kind)?;
        self.insert_with_document(
            scope,
            (kind, document.name.clone()),
            document,
            (source_identity, None),
        )?;
        self.catalog_changed();
        Ok(())
    }

    pub(super) fn insert(
        &mut self,
        scope: Scope,
        key: (ProfileKind, String),
        document: ProfileDocument,
        source_identity: Option<SourceIdentity>,
    ) -> Result<(), SliceError> {
        self.insert_with_document(scope, key, document, (source_identity, None))
    }

    fn insert_with_document(
        &mut self,
        scope: Scope,
        key: (ProfileKind, String),
        mut document: ProfileDocument,
        (source_identity, stored_document): (Option<SourceIdentity>, Option<Vec<u8>>),
    ) -> Result<(), SliceError> {
        // Bare empty preset strings on vector-kind options are EMPTY
        // vectors upstream (`ConfigOptionStrings::deserialize`,
        // Config.hpp:1153-1159); normalize at the parse boundary so the raw
        // and typed views agree on the shape.
        crate::options::json_deserialize::normalize_empty_vector_strings(&mut document.fields);
        crate::options::json_deserialize::normalize_scalar_arrays(&mut document.fields)
            .map_err(invalid)?;
        // Old-profile percentage values for now-absolute keys are erased at
        // file load (`PrintConfig.cpp:8087-8094`, via `set_deserialize`'
        // `handle_legacy`, `Config.cpp:577-579`) — BEFORE the fragments
        // merge into the typed profile, so a `"35%"` `initial_layer_speed`
        // or `"100%"` `support_interface_speed` must never reach the typed
        // composition (the late `raw`-only pass in `compose` cannot undo
        // an already-typed value). Key renames and alias collisions stay
        // in the fragment merge, where the native-anchored alias tests
        // pin them.
        document.fields.retain(|key, value| {
            !(crate::options::legacy::erases_percentage_for_absolute_keys(key)
                && value.token().is_some_and(|token| token.contains('%')))
        });
        if scope == Scope::User
            && key.0 == ProfileKind::Filament
            && document.inherits.as_deref().is_none_or(str::is_empty)
            && document.fields.get("compatible_printers").is_none_or(
                |value| matches!(value, RawConfigValue::List(values) if values.is_empty()),
            )
            && let Some((_, suffix)) = document.name.split_once('@')
            && !suffix.is_empty()
        {
            document.fields.insert(
                "compatible_printers".to_owned(),
                RawConfigValue::List(vec![RawConfigValue::Text(suffix.to_owned())]),
            );
        }
        let position = self.records.len();
        let (kind, identity) = key;
        let Entry::Vacant(scoped) = self.index.entry((scope, kind, identity.clone())) else {
            return Err(invalid(format!(
                "duplicate profile {} within vendor scope",
                document.name
            )));
        };
        if self.direct_imports || document.instantiation.as_deref() != Some("false") {
            let Entry::Vacant(selectable) = self.selectable.entry((kind, identity)) else {
                return Err(invalid(format!(
                    "ambiguous selectable profile {}",
                    document.name
                )));
            };
            selectable.insert(position);
        }
        scoped.insert(position);
        let direct = self.direct_imports
            && (source_identity.is_some()
                || document.inherits.as_deref().is_none_or(str::is_empty));
        self.records.push(Record {
            scope,
            kind,
            document,
            source_identity,
            direct,
            vendor_parent: None,
            stored_document,
        });
        Ok(())
    }

    pub(in crate::profiles) fn parent_position(
        &self,
        record: &Record,
        parent: &str,
    ) -> Option<usize> {
        if matches!(record.scope, Scope::Vendor(_)) {
            return record.vendor_parent;
        }
        let key = (record.scope, record.kind, parent.to_owned());
        if let Some(position) = self.index.get(&key) {
            return Some(*position);
        }
        if record.scope == Scope::User {
            // `find_preset` searches the whole collection, including
            // non-instantiable library templates.
            if let Some(position) = self
                .selectable
                .get(&(record.kind, parent.to_owned()))
                .copied()
            {
                return Some(position);
            }
        }
        self.library_position(record.kind, parent).or_else(|| {
            let position = self.default_position(record.kind);
            (self.document(position).name == parent).then_some(position)
        })
    }

    pub(super) fn library_position(&self, kind: ProfileKind, name: &str) -> Option<usize> {
        self.index
            .get(&(Scope::Vendor(self.library_scope()?), kind, name.to_owned()))
            .copied()
    }

    fn library_scope(&self) -> Option<usize> {
        self.vendor_names
            .iter()
            .position(|name| name == crate::profiles::compatible::ORCA_FILAMENT_LIBRARY)
    }
}

fn shift_index(value: &mut usize, position: usize) -> bool {
    if *value == position {
        return false;
    }
    if *value > position {
        *value -= 1;
    }
    true
}
