//! Ordered vendor installs (`PresetBundle::install_vendor_entries`).

use std::collections::BTreeSet;

use super::document::VendorEntry;
use super::{Catalog, ProfileDocument, Scope, VendorInput, invalid};
use crate::{ProfileKind, SliceError};

// ParallelResolve.hpp::resolve_then_commit
const BATCH_SIZE: usize = 64;

impl Catalog {
    pub(in crate::profiles) fn push_vendor(
        &mut self,
        mut vendor: VendorInput,
    ) -> Result<(), SliceError> {
        let position = self.records.len();
        let vendor_index = self.vendor_names.len();
        let scope = Scope::Vendor(vendor_index);
        self.vendor_names.push(vendor.index.name.clone());
        self.vendor_ids.push(vendor.id.clone());
        self.vendor_versions.push(vendor.index.version.clone());
        let result = self
            .install_vendor(scope, &mut vendor)
            .and_then(|()| super::printer_admission::validate_vendor_printers(self, position));
        if result.is_err() {
            self.records.truncate(position);
            self.index.retain(|_, index| *index < position);
            self.selectable.retain(|_, index| *index < position);
            self.vendor_names.truncate(vendor_index);
            self.vendor_ids.truncate(vendor_index);
            self.vendor_versions.truncate(vendor_index);
            self.vendor_models.truncate(vendor_index);
        }
        result
    }

    fn install_vendor(&mut self, scope: Scope, vendor: &mut VendorInput) -> Result<(), SliceError> {
        // PresetBundle.cpp:614-688 / 8200: a vendor bundle preset is system-scoped
        // whatever its file says in `from` (161 SeeMeCNC and one Flashforge file
        // ship the capital-S spelling). The command line refuses that spelling on
        // a file given by path through load_settings/metadata.rs.
        for document in vendor.files.values_mut() {
            if matches!(document.kind.as_str(), "machine" | "process" | "filament") {
                document.fields.insert(
                    "from".to_owned(),
                    crate::project::raw_settings::RawConfigValue::Text("system".to_owned()),
                );
            }
        }
        let mut take_file = |sub_path: &str| {
            vendor
                .files
                .remove(sub_path)
                .ok_or_else(|| invalid(format!("missing vendor profile file {sub_path}")))
        };
        let mut models = Vec::new();
        for entry in &vendor.index.machine_model_list {
            let document = take_file(&entry.sub_path)?;
            models.extend(super::vendor_models::printer_model(entry, &document));
        }
        self.vendor_models.push(models);
        for (kind, list) in [
            (ProfileKind::Process, &vendor.index.process_list),
            (ProfileKind::Filament, &vendor.index.filament_list),
            (ProfileKind::Machine, &vendor.index.machine_list),
        ] {
            let entries = list
                .iter()
                .map(|entry| Ok((entry, take_file(&entry.sub_path)?)))
                .collect::<Result<Vec<_>, SliceError>>()?;
            self.install_vendor_collection(scope, kind, entries)?;
        }
        Ok(())
    }

    fn install_vendor_collection(
        &mut self,
        scope: Scope,
        kind: ProfileKind,
        entries: Vec<(&VendorEntry, ProfileDocument)>,
    ) -> Result<(), SliceError> {
        let runs = dependency_runs(&entries);
        let mut entries = entries.into_iter();
        for mut remaining in runs {
            while remaining > 0 {
                let count = remaining.min(BATCH_SIZE);
                self.install_vendor_batch(scope, kind, entries.by_ref().take(count))?;
                remaining -= count;
            }
        }
        Ok(())
    }

    fn install_vendor_batch<'a>(
        &mut self,
        scope: Scope,
        kind: ProfileKind,
        entries: impl Iterator<Item = (&'a VendorEntry, ProfileDocument)>,
    ) -> Result<(), SliceError> {
        let batch = entries
            .map(|(entry, document)| {
                let parent = self.resolve_vendor_parent(scope, kind, entry, &document);
                (document, parent)
            })
            .collect::<Vec<_>>();
        for (document, parent) in batch {
            let parent = parent?;
            self.insert(scope, (kind, document.name.clone()), document, None)?;
            self.records.last_mut().unwrap().vendor_parent = parent;
        }
        Ok(())
    }

    fn resolve_vendor_parent(
        &self,
        scope: Scope,
        kind: ProfileKind,
        entry: &VendorEntry,
        document: &ProfileDocument,
    ) -> Result<Option<usize>, SliceError> {
        let Some(name) = document.inherits.as_deref().filter(|name| !name.is_empty()) else {
            return Ok(None);
        };
        self.index
            .get(&(scope, kind, name.to_owned()))
            .copied()
            .or_else(|| self.library_position(kind, name))
            .map(Some)
            .ok_or_else(|| {
                SliceError::InvalidPresetFile(crate::PresetFileFailure::Message(format!(
                    "{} ({}): Can not find inherits: {name}",
                    document.name, entry.sub_path
                )))
            })
    }
}

fn dependencies(document: &ProfileDocument) -> impl Iterator<Item = &str> {
    document
        .inherits
        .iter()
        .filter(|name| !name.is_empty())
        .chain(&document.includes)
        .map(String::as_str)
}

// PresetBundle.cpp:8036–8096: resolve against only earlier runs, splitting
// before an entry that depends on a name declared earlier in the same run.
fn dependency_runs(entries: &[(&VendorEntry, ProfileDocument)]) -> Vec<usize> {
    let referenced: BTreeSet<_> = entries
        .iter()
        .flat_map(|(_, document)| dependencies(document))
        .collect();
    let mut run_names = BTreeSet::new();
    let mut start = 0;
    let mut runs = Vec::new();
    for (position, (_, document)) in entries.iter().enumerate() {
        if dependencies(document).any(|name| run_names.contains(name)) {
            runs.push(position - start);
            run_names.clear();
            start = position;
        }
        if referenced.contains(document.name.as_str()) {
            run_names.insert(document.name.as_str());
        }
    }
    runs.push(entries.len() - start);
    runs
}
