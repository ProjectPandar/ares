use std::collections::{BTreeMap, BTreeSet};

use super::{Catalog, ProfileDocument, Scope, VendorInput, invalid};
use crate::{ProfileKind, SliceError};

pub(super) fn validate_vendor_filament_ids(
    catalog: &Catalog,
    vendor: &VendorInput,
) -> Result<(), SliceError> {
    let mut local = BTreeMap::new();
    for entry in &vendor.index.filament_list {
        let document = vendor
            .files
            .get(&entry.sub_path)
            .ok_or_else(|| invalid(format!("missing vendor profile file {}", entry.sub_path)))?;
        let mut visiting = BTreeSet::new();
        let id = resolve_local_filament_id(document, &local, catalog, &mut visiting);
        if document.instantiation.as_deref() != Some("false")
            && id.is_none()
            && vendor.id != "Template"
        {
            return Err(SliceError::InvalidPresetFile(
                crate::PresetFileFailure::Message(format!(
                    "can not find filament_id for {}",
                    document.name
                )),
            ));
        }
        if let Some(id) = id {
            local.insert(document.name.clone(), id);
        }
    }
    Ok(())
}

fn resolve_local_filament_id(
    document: &ProfileDocument,
    local: &BTreeMap<String, String>,
    catalog: &Catalog,
    visiting: &mut BTreeSet<(bool, String)>,
) -> Option<String> {
    if let Some(id) = document_filament_id(document) {
        return Some(id);
    }
    document.inherits.as_deref().and_then(|parent| {
        local
            .get(parent)
            .cloned()
            .or_else(|| resolve_catalog_filament_id(parent, catalog, visiting))
    })
}

fn resolve_catalog_filament_id(
    name: &str,
    catalog: &Catalog,
    visiting: &mut BTreeSet<(bool, String)>,
) -> Option<String> {
    let scope = catalog
        .vendor_names
        .iter()
        .position(|vendor| vendor == crate::profiles::compatible::ORCA_FILAMENT_LIBRARY)?;
    let position =
        *catalog
            .index
            .get(&(Scope::Vendor(scope), ProfileKind::Filament, name.to_owned()))?;
    let document = &catalog.records[position].document;
    let key = (false, document.name.clone());
    if !visiting.insert(key.clone()) {
        return None;
    }
    if let Some(id) = document_filament_id(document) {
        visiting.remove(&key);
        return Some(id);
    }
    let id = document
        .inherits
        .as_deref()
        .and_then(|parent| resolve_catalog_filament_id(parent, catalog, visiting));
    visiting.remove(&key);
    id
}

fn document_filament_id(document: &ProfileDocument) -> Option<String> {
    document
        .fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("filament_id"))
        .and_then(|(_, value)| value.token())
        .filter(|id| !id.is_empty())
}
