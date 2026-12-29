//! PresetBundle loading: vendor/import insertion and scope index
//! building (`PresetCollection::load_presets`, `import_json_presets`).

mod json_split;

use super::ProfileDocument;
use super::document::CatalogInput;
use super::{Catalog, Record, Scope, invalid, invalid_json};
use crate::profiles::ProfileKind;
use std::collections::{BTreeMap, btree_map::Entry};

use crate::{
    OptionValueKind, PresetAdmissionError, PresetAdmissionReason, SliceError,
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
                    == (document
                        .fields
                        .get("from")
                        .and_then(|value| value.token())
                        .as_deref()
                        == Some("system")))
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
        Ok((resolved, admitted.parent.as_ref()))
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
            for document in package.profiles {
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
            system_overrides: BTreeMap::new(),
            vendor_names: Vec::new(),
            vendor_ids: Vec::new(),
            vendor_versions: Vec::new(),
            vendor_models: Vec::new(),
            installed_printers: None,
            direct_imports: false,
            manifest_sources: Vec::new(),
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
            if let Some(parent) = record.vendor_parent.as_mut() {
                if *parent > position {
                    *parent -= 1;
                } else if *parent == position {
                    record.vendor_parent = None;
                }
            }
        }
        self.index.retain(|_, value| {
            if *value == position {
                false
            } else {
                if *value > position {
                    *value -= 1;
                }
                true
            }
        });
        self.selectable.retain(|_, value| {
            if *value == position {
                false
            } else {
                if *value > position {
                    *value -= 1;
                }
                true
            }
        });
        Ok(true)
    }

    pub(in crate::profiles) fn replace_user_preset(
        &mut self,
        document: ProfileDocument,
    ) -> Result<(), SliceError> {
        let kind = ProfileKind::parse(&document.kind)?;
        let name = document.name.clone();
        if let Some((system, _, _)) = self.existing_preset(kind, &name)
            && system
        {
            return Err(invalid(format!(
                "Preset {name:?} is a system preset and cannot be replaced"
            )));
        }
        self.remove_user_preset(kind, &name)?;
        self.push_import(document)
    }

    /// `PresetBundle::import_json_presets` holding semantics: imports join
    /// the user scope.
    pub(in crate::profiles) fn push_import(
        &mut self,
        document: ProfileDocument,
    ) -> Result<(), SliceError> {
        self.push_document(Scope::User, document, None)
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
        )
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
        self.insert(
            Scope::User,
            (ProfileKind::Filament, key.clone()),
            document,
            source_identity.cloned(),
        )?;
        Ok(key)
    }

    fn push_document(
        &mut self,
        scope: Scope,
        document: ProfileDocument,
        source_identity: Option<SourceIdentity>,
    ) -> Result<(), SliceError> {
        let kind = ProfileKind::parse(&document.kind)?;
        self.insert(
            scope,
            (kind, document.name.clone()),
            document,
            source_identity,
        )
    }

    pub(super) fn insert(
        &mut self,
        scope: Scope,
        key: (ProfileKind, String),
        mut document: ProfileDocument,
        source_identity: Option<SourceIdentity>,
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

/// A loaded filament file's empty `filament_options_with_variant` list counts as
/// the registered PrintConfigDef default once per variant of that file
/// (`OrcaSlicer.cpp:3753-3759`, `Config.hpp:563-566`; ARD-0131).
fn normalize_loaded_filament_variants(
    fields: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), SliceError> {
    crate::options::json_deserialize::normalize_empty_vector_strings(fields);
    crate::options::json_deserialize::normalize_scalar_arrays(fields).map_err(invalid)?;
    let variant_count = if fields.contains_key("filament_extruder_variant") {
        raw_vector_len(fields, "filament_extruder_variant")
    } else {
        1
    };
    if variant_count == 0 {
        return Ok(());
    }
    for &key in crate::filament_options_with_variant() {
        if key == "filament_extruder_variant" {
            continue;
        }
        let Some(definition) = crate::option_definition(key) else {
            continue;
        };
        let empty = fields.get(key).is_some_and(|value| match value {
            RawConfigValue::List(values) => {
                values.is_empty()
                    || (definition.kind != OptionValueKind::Strings
                        && matches!(values.first(), Some(RawConfigValue::Text(text)) if text.is_empty()))
            }
            _ => false,
        });
        if !empty {
            continue;
        }
        let Some(RawConfigValue::List(defaults)) =
            crate::profiles::filament_definition_default_value(key)?
        else {
            continue;
        };
        let Some(default) = defaults.into_iter().next() else {
            continue;
        };
        fields.insert(
            key.to_owned(),
            RawConfigValue::List(vec![default; variant_count]),
        );
    }
    Ok(())
}

fn raw_vector_len(fields: &BTreeMap<String, RawConfigValue>, key: &str) -> usize {
    match fields.get(key) {
        Some(RawConfigValue::List(values)) => values.len(),
        Some(RawConfigValue::Text(token)) => crate::option_definition(key)
            .and_then(|definition| {
                crate::options::json_deserialize::decode(definition.kind, token).ok()
            })
            .map_or(1, |decoded| decoded.len()),
        Some(value) => value.len(),
        None => 0,
    }
}
