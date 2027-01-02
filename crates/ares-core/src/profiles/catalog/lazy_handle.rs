//! On-demand vendor loading for `PresetCatalogHandle` so CLI `.3mf` and single-preset
//! operations only read and parse `OrcaFilamentLibrary` plus the referenced vendor(s),
//! while full-catalog queries materialize all registered vendors identically on first access.

use std::{collections::BTreeMap, sync::OnceLock};

use super::{
    Catalog, PresetCatalogHandle, ProfileDocument, VendorManifest,
    document::{VendorIndex, VendorInput},
    invalid,
};
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};

type FileLoader = Box<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

pub(super) struct LazyVendorSlot {
    id: String,
    index: VendorIndex,
    load_file: FileLoader,
    input: OnceLock<Result<VendorInput, SliceError>>,
    isolated: OnceLock<Result<Catalog, SliceError>>,
}

impl LazyVendorSlot {
    fn sub_paths(&self) -> impl Iterator<Item = &str> {
        self.index
            .machine_model_list
            .iter()
            .map(|entry| entry.sub_path.as_str())
            .chain(
                self.index
                    .machine_list
                    .iter()
                    .chain(&self.index.process_list)
                    .chain(&self.index.filament_list)
                    .map(|entry| entry.sub_path.as_str()),
            )
    }

    fn parse_all_files(&self) -> Result<VendorInput, SliceError> {
        let mut parsed = BTreeMap::new();
        let names = self.index.preset_row_names();
        for sub_path in self.sub_paths() {
            let bytes = (self.load_file)(sub_path).map_err(SliceError::InvalidInput)?;
            let document =
                ProfileDocument::from_catalog_vendor_file(&bytes, names.get(sub_path).copied())
                    .map_err(|error| self.invalid_file_message(sub_path, &error))?;
            parsed.insert(sub_path.to_owned(), document);
        }
        Ok(VendorInput {
            id: self.id.clone(),
            index: self.index.clone(),
            files: parsed,
        })
    }

    fn invalid_file_message(&self, sub_path: &str, error: &str) -> SliceError {
        invalid(format!(
            "invalid vendor {} profile JSON ({sub_path}): {error}",
            self.id
        ))
    }

    pub(super) fn load_input(&self) -> Result<&VendorInput, SliceError> {
        self.input
            .get_or_init(|| self.parse_all_files())
            .as_ref()
            .map_err(Clone::clone)
    }
}

#[derive(Default)]
pub(super) struct LazyVendors {
    pub(super) vendors: Vec<LazyVendorSlot>,
    owners: BTreeMap<(ProfileKind, String), Vec<usize>>,
    unnamed_vendors: Vec<usize>,
    library_slot: Option<usize>,
    full: OnceLock<Result<Catalog, SliceError>>,
}

impl LazyVendors {
    fn index_list_entries(
        &mut self,
        slot: usize,
        kind: ProfileKind,
        list: &[super::document::VendorEntry],
    ) -> bool {
        let mut has_unnamed = false;
        for entry in list {
            let Some(name) = entry.row_name() else {
                has_unnamed = true;
                continue;
            };
            let slots = self.owners.entry((kind, name.to_owned())).or_default();
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
        has_unnamed
    }

    pub(super) fn push(&mut self, manifest: VendorManifest, load_file: FileLoader) {
        let slot = self.vendors.len();
        if manifest.index.name == crate::profiles::compatible::ORCA_FILAMENT_LIBRARY
            || manifest.id == crate::profiles::compatible::ORCA_FILAMENT_LIBRARY
        {
            self.library_slot.get_or_insert(slot);
        }
        let mut has_unnamed = false;
        for (kind, list) in [
            (ProfileKind::Machine, &manifest.index.machine_list),
            (ProfileKind::Process, &manifest.index.process_list),
            (ProfileKind::Filament, &manifest.index.filament_list),
        ] {
            has_unnamed |= self.index_list_entries(slot, kind, list);
        }
        if has_unnamed {
            self.unnamed_vendors.push(slot);
        }
        self.vendors.push(LazyVendorSlot {
            id: manifest.id,
            index: manifest.index,
            load_file,
            input: OnceLock::new(),
            isolated: OnceLock::new(),
        });
    }

    pub(super) fn full_catalog<'a>(&'a self, base: &Catalog) -> Result<&'a Catalog, SliceError> {
        self.full
            .get_or_init(|| {
                let mut catalog = base.clone();
                for vendor in &self.vendors {
                    catalog.push_vendor(vendor.load_input()?.clone())?;
                }
                Ok(catalog)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn isolated_catalog(&self, slot: usize) -> Result<&Catalog, SliceError> {
        self.vendors[slot]
            .isolated
            .get_or_init(|| {
                let mut catalog = Catalog::empty();
                if let Some(lib) = self.library_slot
                    && lib != slot
                {
                    catalog.push_vendor(self.vendors[lib].load_input()?.clone())?;
                }
                catalog.push_vendor(self.vendors[slot].load_input()?.clone())?;
                Ok(catalog)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    pub(super) fn system_config(
        &self,
        base: &Catalog,
        kind: ProfileKind,
        name: &str,
    ) -> Result<Option<ProjectSettingsRaw>, SliceError> {
        if let Some(raw) = base.system_overrides.get(&(kind, name.to_owned())) {
            return Ok(raw.clone());
        }
        if let Some(full) = self.full.get() {
            return super::super::project_refresh::preset::system_config(
                full.as_ref().map_err(Clone::clone)?,
                kind,
                name,
            );
        }
        if let Some(raw) = super::super::project_refresh::preset::system_config(base, kind, name)? {
            return Ok(Some(raw));
        }
        let mut candidates: Vec<usize> = self
            .owners
            .get(&(kind, name.to_owned()))
            .cloned()
            .unwrap_or_default();
        for &slot in &self.unnamed_vendors {
            if !candidates.contains(&slot) {
                candidates.push(slot);
            }
        }
        match candidates.as_slice() {
            [] => Ok(None),
            &[slot] => {
                let isolated = self.isolated_catalog(slot)?;
                super::super::project_refresh::preset::system_config(isolated, kind, name)
            }
            _ => {
                let full = self.full_catalog(base)?;
                super::super::project_refresh::preset::system_config(full, kind, name)
            }
        }
    }
}

impl PresetCatalogHandle {
    /// Registers a vendor manifest whose profile JSON files are read and parsed
    /// lazily only when a preset owned by that vendor (or a full-catalog query)
    /// is accessed.
    pub fn add_lazy_vendor_manifest(
        &mut self,
        manifest: VendorManifest,
        load_file: impl Fn(&str) -> Result<Vec<u8>, String> + Send + Sync + 'static,
    ) {
        debug_assert!(
            self.lazy
                .as_ref()
                .is_none_or(|lazy| lazy.full.get().is_none()),
            "cannot register lazy vendor after full catalog materialization"
        );
        self.lazy
            .get_or_insert_with(LazyVendors::default)
            .push(manifest, Box::new(load_file));
    }

    pub(in crate::profiles) fn system_config(
        &self,
        kind: ProfileKind,
        name: &str,
    ) -> Result<Option<ProjectSettingsRaw>, SliceError> {
        match &self.lazy {
            Some(lazy) => lazy.system_config(&self.catalog, kind, name),
            None => super::super::project_refresh::preset::system_config(&self.catalog, kind, name),
        }
    }

    pub(super) fn materialize_lazy(&mut self) -> Result<(), SliceError> {
        if let Some(lazy) = self.lazy.take() {
            for vendor in &lazy.vendors {
                std::sync::Arc::make_mut(&mut self.catalog)
                    .push_vendor(vendor.load_input()?.clone())?;
            }
        }
        Ok(())
    }
}
