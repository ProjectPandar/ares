mod chain;
mod cli_metadata;
mod cli_slots;
mod compose;
mod defaults;
mod document;
mod filament_id_admission;
mod filament_slots;
mod guide;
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
pub(super) use raw::applies as applies_loaded_option;
mod source_records;
mod store;
pub use source_records::LoadedPresetSources;
mod vendor_install;
mod vendor_models;

use std::collections::BTreeMap;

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
pub use printer_models::CurrentPrinter;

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

#[derive(Clone)]
pub(super) struct Catalog {
    records: Vec<Record>,
    source_records: Vec<source_records::SourceRecord>,
    index: BTreeMap<(Scope, ProfileKind, String), usize>,
    selectable: BTreeMap<(ProfileKind, String), usize>,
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
}

#[derive(Clone)]
pub(in crate::profiles) struct Record {
    scope: Scope,
    kind: ProfileKind,
    document: ProfileDocument,
    source_identity: Option<SourceIdentity>,
    direct: bool,
    vendor_parent: Option<usize>,
}

#[derive(Deserialize)]
struct SelectionInput {
    machine: String,
    process: String,
    filaments: Vec<String>,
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
    catalog: Catalog,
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

    pub fn new() -> Self {
        Self {
            catalog: Catalog::empty(),
            lazy: None,
            bambu_filament_ids: BambuFilamentIds::default(),
        }
    }

    /// Parses the same `{vendors, imports}` transport used by profile slicing.
    pub fn from_json(input: &str) -> Result<Self, SliceError> {
        Ok(Self {
            catalog: Catalog::from_json(input)?,
            lazy: None,
            bambu_filament_ids: BambuFilamentIds::default(),
        })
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
        self.catalog.push_vendor(vendor)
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
        self.catalog.push_vendor(VendorInput {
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
            self.catalog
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
        let documents = super::import::parse_import_documents(input, filename)?;
        // A stored child may be restored before its parent; insertion is index
        // based, so resolving happens after the whole batch is in the catalog.
        for document in documents {
            self.catalog.push_import(document)?;
        }
        Ok(())
    }

    /// Replace an existing user preset document in place, as Save As
    /// overwriting a user preset does (`Preset.cpp:3496-3650`).
    pub fn replace_import(&mut self, input: &[u8], filename: &str) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        let documents = super::import::parse_import_documents(input, filename)?;
        for document in documents {
            self.catalog.replace_user_preset(document)?;
        }
        Ok(())
    }

    /// Remove one user preset (`PresetCollection::delete_preset`).
    pub fn remove_preset(&mut self, kind: ProfileKind, name: &str) -> Result<bool, SliceError> {
        self.materialize_lazy()?;
        self.catalog.remove_user_preset(kind, name)
    }

    /// `PresetCollection::delete_current_preset`: user preset, and a root
    /// preset only while no preset inherits it.
    pub fn delete_preset(&mut self, kind: ProfileKind, name: &str) -> Result<bool, SliceError> {
        self.materialize_lazy()?;
        if !self.catalog.can_delete_user(kind, name) {
            return Ok(false);
        }
        self.catalog.remove_user_preset(kind, name)
    }

    pub fn preset_has_children(&self, kind: ProfileKind, name: &str) -> bool {
        self.catalog().has_children(kind, name)
    }

    /// Selectable printers in collection order (`Preset.cpp:3355`), grouped
    /// by their owning vendor. `PresetComboBoxes.cpp:1170-1186` skips presets
    /// that are not visible: load-time visibility is
    /// `instantiation != "false"` (`Preset.cpp:1663`), and printers with
    /// unresolvable parents never enter the collection (`Preset.cpp:1685-1691`).
    /// The installed printers (`set_installed_printers`) then hide the
    /// printers `set_visible_from_appconfig` hides. Model and variant are the
    /// resolved config values.
    pub fn printers(&self) -> Vec<SelectablePrinter> {
        let catalog = self.catalog();
        catalog
            .printer_identities()
            .filter(|(position, model, variant)| {
                catalog.is_visible_printer(*position, (model, variant))
            })
            .map(|(position, printer_model, printer_variant)| {
                let document = catalog.document(position);
                SelectablePrinter {
                    vendor: if catalog.is_user_scope(position) {
                        "user".to_owned()
                    } else {
                        catalog.vendor_name(position).to_owned()
                    },
                    name: document.name.clone(),
                    printer_model,
                    printer_variant,
                }
            })
            .collect()
    }

    pub fn name_taken(&self, kind: ProfileKind, name: &str) -> bool {
        self.catalog().name_taken(kind, name)
    }

    /// Version a saved user preset receives for this preset's collection
    /// (`PresetBundle.cpp:7987-7991`).
    pub fn preset_version(&self, kind: ProfileKind, name: &str) -> Option<String> {
        let catalog = self.catalog();
        let position = catalog.selectable_position(kind, name)?;
        catalog
            .vendor_version(position)
            .filter(|version| !version.is_empty())
            .and_then(crate::project::preset_version::parse)
    }

    pub fn process_name_taken(&self, name: &str) -> bool {
        self.name_taken(ProfileKind::Process, name)
    }

    pub fn filter_compatible(
        &self,
        printer: &str,
        process: Option<&str>,
    ) -> Result<FilteredPresets, SliceError> {
        super::compatible::filter_with_catalog(self.catalog(), printer, process)
    }

    /// The print a selection of `printer` holds after `PresetBundle::update_compatible` with
    /// `PresetSelectCompatibleType::Always`: `current` while compatible, else the best
    /// `PreferedPrintProfileMatch` against `current` and the printer's `default_print_profile`
    /// (`PresetBundle.cpp:8635-8639`), or the initialized collection default
    /// when no ordinary print is compatible. A `current` that names no loaded print, such as
    /// `""`, is a cleared selection (`Preset.cpp:4335-4357`).
    pub fn compatible_print(
        &self,
        printer: &str,
        current: Option<&str>,
    ) -> Result<Option<String>, SliceError> {
        super::compatible::compatible_print(self.catalog(), printer, current)
    }

    /// The installed filament set after `PresetBundle::load_installed_filaments`
    /// seeds it (`PresetBundle.cpp:2541-2600`).
    pub fn installed_filaments(&self, installed: &[String]) -> Result<Vec<String>, SliceError> {
        super::compatible::installed_filaments(self.catalog(), installed)
    }

    /// The filament of each slot after `PresetBundle::update_compatible(Always)`
    /// (`PresetBundle.cpp:8650-8673`) for the printer and process, with the
    /// system filaments of `installed` visible.
    pub fn select_compatible_filaments(
        &self,
        (printer, process): (&str, Option<&str>),
        filaments: &[String],
        installed: &[String],
    ) -> Result<Vec<String>, SliceError> {
        super::compatible::select_compatible_filaments(
            self.catalog(),
            (printer, process),
            filaments,
            installed,
        )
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
