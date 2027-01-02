mod chain;
mod user_presets_for_printer;
pub(in crate::profiles) use chain::filament_installed;
pub use user_presets_for_printer::UserPresetForPrinter;
mod cli_metadata;
mod cli_slots;
mod compose;
mod defaults;
mod document;
mod effective;
mod filament_id_admission;
mod filament_slots;
mod guide;
mod handle;
mod includes;
pub(crate) use includes::is_print_option;
mod installed_printers;
mod lazy_handle;
mod model_info;
mod preset_values;
mod printer_admission;
mod printer_models;
#[allow(unused_imports)]
mod raw;
mod selection_catalog;
pub(super) use raw::applies as applies_loaded_option;
mod source_records;
mod store;
pub use source_records::LoadedPresetSources;
pub(in crate::profiles) use source_records::{generic_library_name, resolved_fields};
pub(in crate::profiles) use vendor_chain::{
    LevelContext, VendorChainHooks, apply_vendor_level, resolve_vendor_chain,
};
mod vendor_chain;
mod vendor_install;
mod vendor_models;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;

use super::ProfileKind;
use super::composition::ComposedProfile;
use super::composition::ProfileSelection;
use crate::{
    FilteredPresets, SliceError,
    profiles::SourceIdentity,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(in crate::profiles) use chain::MissingParentLink;
pub(super) use document::ProfileDocument;
use document::VendorInput;
pub use document::{PresetInheritanceSource, VendorManifest, preset_inheritance_source};
pub(in crate::profiles) use document::{fold_inherited_from, last_wins_object};
pub use guide::{GuideFilament, GuideModel, guide_models};
pub use installed_printers::InstalledPrinters;
pub use model_info::PrinterModelInfo;
pub(crate) use model_info::VendorType;
pub use preset_values::PresetValues;
pub use printer_models::{CurrentPrinter, printer_preset_variant_value};

/// `Catalog::compose` result: the fully resolved profile, the merged raw
/// presence view, and per-filament raw views for the 3MF slot overlay.
pub(super) struct ComposedSelection {
    pub(super) profile: ComposedProfile,
    pub(super) raw: ProjectSettingsRaw,
    /// One merged raw per selected filament (chain fields only).
    pub(super) filament_raws: Vec<ProjectSettingsRaw>,
}

/// Record ownership: a vendor scope per loaded vendor, plus the user scope
/// for imported presets (the trailing empty vendor name in the one-shot
/// transport).
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Scope {
    Default,
    Vendor(usize),
    User,
}

pub(in crate::profiles) struct ChainState {
    pub(in crate::profiles) raw: ProjectSettingsRaw,
    pub(in crate::profiles) filament_id: String,
}

#[derive(Default)]
pub(in crate::profiles) struct CatalogCache {
    chains: Mutex<HashMap<usize, Arc<ChainState>>>,
    include_diffs: Mutex<HashMap<usize, Arc<BTreeMap<String, RawConfigValue>>>>,
    parents: Mutex<Option<std::collections::HashSet<usize>>>,
}

impl Clone for CatalogCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl CatalogCache {
    fn clear(&self) {
        self.chains
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.include_diffs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        *self.parents.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[derive(Clone)]
pub(crate) struct Catalog {
    records: Vec<Record>,
    source_records: Vec<source_records::SourceRecord>,
    index: BTreeMap<(Scope, ProfileKind, String), usize>,
    selectable: BTreeMap<(ProfileKind, String), usize>,
    /// Selectable record positions per kind in `PresetCollection` order
    /// (`Preset.hpp:1036-1044`), computed on first use and cleared by
    /// `catalog_changed`.
    selectable_order: std::sync::OnceLock<BTreeMap<ProfileKind, Vec<usize>>>,
    /// PresetBundle.cpp:724–758. A selected but unusable bundle leaves a miss.
    pub(super) system_overrides: BTreeMap<(ProfileKind, String), Option<ProjectSettingsRaw>>,
    /// Vendor index name per vendor scope (`VendorProfile::name`).
    vendor_names: Vec<String>,
    /// Vendor id per vendor scope (`VendorProfile::id`, the `PresetBundle::vendors` key).
    vendor_ids: Vec<String>,
    vendor_versions: Vec<String>,
    /// `VendorProfile::models` per vendor scope.
    vendor_models: Vec<Vec<vendor_models::PrinterModelProfile>>,
    /// The `AppConfig` vendors section; `None` until the caller sets one.
    installed_printers: Option<InstalledPrinters>,
    /// Set by the sparse `--load-settings` entry: imports compose as single
    /// records, matching typed files without inherits that bypass Native's
    /// resolver (`OrcaSlicer.cpp:2121-2123`). The preset-bundle/catalog entry
    /// keeps the full `PresetBundle` chain walk for its user imports.
    direct_imports: bool,
    manifest_sources: Vec<SourceIdentity>,
    pub(in crate::profiles) cache: CatalogCache,
}

#[derive(Clone)]
pub(in crate::profiles) struct Record {
    scope: Scope,
    kind: ProfileKind,
    document: ProfileDocument,
    source_identity: Option<SourceIdentity>,
    direct: bool,
    vendor_parent: Option<usize>,
    stored_document: Option<Vec<u8>>,
}

#[derive(Deserialize)]
pub(crate) struct SelectionInput {
    pub(crate) machine: String,
    pub(crate) process: String,
    pub(crate) filaments: Vec<String>,
}

/// One selectable printer for the listing API: `PresetComboBoxes.cpp:1170-1186`
/// shows name grouped by vendor; the model/variant columns come from the
/// preset's own config (`ConfigWizard` grouping), read here so TS never
/// parses preset bodies.
#[derive(Debug, serde::Serialize)]
pub struct SelectablePrinter {
    pub vendor: String,
    pub name: String,
    pub printer_model: String,
    pub printer_variant: String,
}

/// Filament preset ordering (`Preset.hpp:1023-1041`): Generic prefixed names first,
/// then lexicographic byte order.
pub(in crate::profiles) fn sort_key(name: &str) -> (bool, &str) {
    (!name.starts_with("Generic "), name)
}

pub(super) fn document_text(document: &ProfileDocument, key: &str) -> String {
    match document.fields.get(key) {
        Some(RawConfigValue::Text(value)) => value.clone(),
        _ => String::new(),
    }
}

/// Stateful preset catalog (`PresetBundle` holding semantics:
/// `PresetCollection::load_presets` keeps loaded vendors in the collection;
/// `import_json_presets` adds user imports). Filtering reuses the loaded
/// records without re-parsing vendor data per call.
pub struct PresetCatalogHandle {
    catalog: Arc<Catalog>,
    lazy: Option<lazy_handle::LazyVendors>,
    bambu_filament_ids: BambuFilamentIds,
}

mod bambu_ids;
use bambu_ids::BambuFilamentIds;

impl PresetCatalogHandle {
    pub(super) fn catalog(&self) -> &Catalog {
        let Some(lazy) = &self.lazy else {
            return &self.catalog;
        };
        lazy.full_catalog(&self.catalog)
            .expect("lazy system preset catalog failed to materialize")
    }

    pub(super) fn catalog_arc(&self) -> Arc<Catalog> {
        if self.lazy.is_none() {
            Arc::clone(&self.catalog)
        } else {
            Arc::new(self.catalog().clone())
        }
    }

    pub fn new() -> Self {
        Self {
            catalog: Arc::new(Catalog::empty()),
            lazy: None,
            bambu_filament_ids: BambuFilamentIds::default(),
        }
    }

    /// Parses the same `{vendors, imports}` transport used by profile slicing.
    pub fn from_json(input: &str) -> Result<Self, SliceError> {
        Ok(Self {
            catalog: Arc::new(Catalog::from_json(input)?),
            lazy: None,
            bambu_filament_ids: BambuFilamentIds::default(),
        })
    }

    pub fn load_preset_bundle_from_catalog(&self, json: &str) -> Result<(), SliceError> {
        super::project_selection::loaded::load_preset_bundle_catalog(json, self.catalog_arc())
    }

    /// Installed printer catalog from BBLPrinterAgent.cpp:36–65. An unreadable
    /// mapping leaves the print-job projection in Orca's ID space.
    pub fn load_bambu_filament_ids(&mut self, input: &[u8]) {
        self.bambu_filament_ids = serde_json::from_slice(input).unwrap_or_default();
    }

    pub(crate) fn bambu_filament_id<'a>(&'a self, orca_id: &'a str) -> &'a str {
        self.bambu_filament_ids
            .filaments
            .get(orca_id)
            .map_or(orca_id, |entry| entry.bambu_id.as_str())
    }

    /// One vendor envelope `{id, index, files}` as JSON bytes, exactly the
    /// one-shot transport's `vendors[]` element.
    pub fn add_vendor(&mut self, vendor_json: &[u8]) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        let vendor: VendorInput = serde_json::from_slice(super::without_utf8_bom(vendor_json))
            .map_err(|error| invalid(format!("invalid vendor profile JSON: {error}")))?;
        Arc::make_mut(&mut self.catalog).push_vendor(vendor)
    }

    /// Adds one vendor from its parsed manifest and raw profile file bytes,
    /// parsing each file directly into `ProfileDocument` without building or
    /// re-serializing an intermediate JSON envelope.
    pub fn add_vendor_manifest<'a>(
        &mut self,
        manifest: VendorManifest,
        files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        let mut parsed = BTreeMap::new();
        let names = manifest.index.preset_row_names();
        for (sub_path, bytes) in files {
            let document =
                ProfileDocument::from_catalog_vendor_file(bytes, names.get(sub_path).copied())
                    .map_err(|error| {
                        invalid(format!(
                            "invalid vendor {} profile JSON ({sub_path}): {error}",
                            manifest.id
                        ))
                    })?;
            parsed.insert(sub_path.to_owned(), document);
        }
        Arc::make_mut(&mut self.catalog).push_vendor(VendorInput {
            id: manifest.id,
            index: manifest.index,
            files: parsed,
        })
    }

    /// PresetBundle.cpp:403–481 finds the vendor in the installation before
    /// opening the data directory's copy. Only that bundle can supply the name.
    pub fn select_system_vendor(
        &mut self,
        installed: &VendorManifest,
        source: &crate::UpwardMachineSource,
        load: impl FnOnce() -> Option<Self>,
    ) {
        let index = &installed.index;
        let filaments = source
            .system_filaments()
            .iter()
            .map(|name| (ProfileKind::Filament, name.as_str(), &index.filament_list));
        let mut listed = [
            (
                ProfileKind::Machine,
                source.system_printer(),
                &index.machine_list,
            ),
            (
                ProfileKind::Process,
                source.system_process(),
                &index.process_list,
            ),
        ]
        .into_iter()
        .chain(filaments)
        .filter(|(_, name, list)| {
            !name.is_empty() && list.iter().any(|entry| entry.row_name() == Some(*name))
        })
        .peekable();
        if listed.peek().is_none() {
            return;
        }
        let vendor = load();
        for (kind, name, _) in listed {
            Arc::make_mut(&mut self.catalog)
                .system_overrides
                .entry((kind, name.to_owned()))
                .or_insert_with(|| {
                    let bundle = vendor.as_ref()?;
                    bundle.system_config(kind, name).ok().flatten()
                });
        }
    }

    /// CLI:2793–2817 refreshes resolvable system filaments without compacting slots.
    pub(crate) fn refresh_direct(
        &self,
        raw: &ProjectSettingsRaw,
        flags: (bool, bool),
    ) -> Result<(ProjectSettingsRaw, bool), SliceError> {
        super::project_refresh::direct_refresh_handle(self, raw, flags)
    }

    pub(crate) fn refresh_direct_filaments(
        &self,
        raw: &crate::project::raw_settings::ProjectSettingsRaw,
    ) -> Result<crate::project::raw_settings::ProjectSettingsRaw, SliceError> {
        super::project_refresh::direct_refresh_filaments_handle(self, raw)
    }

    /// An Orca preset JSON or `.orca_*`/`.zip` import, reusing the bundle
    /// importer (`PresetBundle.cpp:1304-1549`).
    pub fn add_import(&mut self, input: &[u8], filename: &str) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        for imported in super::import::parse_import_documents(input, filename)? {
            Arc::make_mut(&mut self.catalog)
                .push_import(imported.document, Some(imported.stored_document))?;
        }
        Ok(())
    }

    /// Replace an existing user preset document in place, as Save As
    /// overwriting a user preset does (`Preset.cpp:3496-3650`).
    pub fn replace_import(&mut self, input: &[u8], filename: &str) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        let documents = super::import::parse_import_documents(input, filename)?;
        for imported in documents {
            Arc::make_mut(&mut self.catalog)
                .replace_user_preset(imported.document, Some(imported.stored_document))?;
        }
        Ok(())
    }

    /// Remove one user preset (`PresetCollection::delete_preset`).
    pub fn remove_preset(&mut self, kind: ProfileKind, name: &str) -> Result<bool, SliceError> {
        self.materialize_lazy()?;
        Arc::make_mut(&mut self.catalog).remove_user_preset(kind, name)
    }

    /// `PresetCollection::delete_current_preset`: user preset, and a root
    /// preset only while no preset inherits it.
    pub fn delete_preset(&mut self, kind: ProfileKind, name: &str) -> Result<bool, SliceError> {
        self.materialize_lazy()?;
        if !self.catalog.can_delete_user(kind, name) {
            return Ok(false);
        }
        Arc::make_mut(&mut self.catalog).remove_user_preset(kind, name)
    }

    pub fn preset_has_children(&self, kind: ProfileKind, name: &str) -> bool {
        self.catalog().has_children(kind, name)
    }
}

impl Default for PresetCatalogHandle {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn selection(input: &str) -> Result<ProfileSelection, SliceError> {
    let input: SelectionInput = serde_json::from_str(input).map_err(invalid_json)?;
    ProfileSelection::new(input.process, input.machine, input.filaments)
}

fn invalid_json(error: serde_json::Error) -> SliceError {
    invalid(format!(
        "invalid profile catalog or selection JSON: {error}"
    ))
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}
