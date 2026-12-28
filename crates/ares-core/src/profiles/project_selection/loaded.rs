//! The GUI's loaded `PresetBundle`: `load_presets` runs at startup (GUI_App.cpp:3723) and after the
//! configuration wizard (ConfigWizard.cpp:2597), padding each preset's variant vectors as it loads
//! (Preset.cpp:1930, 1944). Every later `load_config_model` selects from those collections.

use super::collection::Collection;
use crate::{
    ProfileKind, SliceError,
    profiles::catalog::{Catalog, PresetCatalogHandle},
};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// A catalog with its process, printer and filament collections, loaded on first use.
pub(crate) struct LoadedCatalog {
    json: String,
    pub(in crate::profiles) catalog: Catalog,
    collections: OnceLock<[Collection; 3]>,
    source_handle: Option<u64>,
    deferred: [bool; 3],
}

/// The last catalog loaded, so a session loads and pads its catalog once.
static LAST: Mutex<Option<Arc<LoadedCatalog>>> = Mutex::new(None);

/// The loaded catalog of `json`: the last one when `json` is unchanged.
pub(crate) fn loaded_catalog(json: &str) -> Result<Arc<LoadedCatalog>, SliceError> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(loaded) = last.as_ref().filter(|loaded| loaded.json == json) {
        return Ok(Arc::clone(loaded));
    }
    let loaded = Arc::new(LoadedCatalog {
        json: json.to_owned(),
        catalog: Catalog::from_json(json)?,
        collections: OnceLock::new(),
        source_handle: None,
        deferred: [false; 3],
    });
    *last = Some(Arc::clone(&loaded));
    Ok(loaded)
}

fn pending_imports(catalog: &Catalog) -> [bool; 3] {
    let mut pending = [false; 3];
    for position in 0..catalog.record_count() {
        if !catalog.is_selectable_record(position)
            || !catalog.is_user_scope(position)
            || catalog.missing_parent(position).is_none()
        {
            continue;
        }
        if let Ok(kind) = ProfileKind::parse(&catalog.document(position).kind) {
            pending[kind as usize] = true;
        }
    }
    pending
}

fn append_imported_collections(
    loaded: &mut LoadedCatalog,
    positions: std::ops::Range<usize>,
) -> Result<(), SliceError> {
    const KINDS: [ProfileKind; 3] = [
        ProfileKind::Process,
        ProfileKind::Filament,
        ProfileKind::Machine,
    ];
    let Some(collections) = loaded.collections.get_mut() else {
        return Ok(());
    };
    let catalog = &loaded.catalog;
    let deferred = &mut loaded.deferred;
    let mut touched = [false; 3];
    for position in positions {
        let kind = ProfileKind::parse(&catalog.document(position).kind)?;
        let index = kind as usize;
        touched[index] = true;
        if catalog.missing_parent(position).is_some() {
            deferred[index] = true;
            continue;
        }
        collections[index].add_imported(catalog, position)?;
    }
    for index in 0..3 {
        if !touched[index] || !deferred[index] {
            continue;
        }
        collections[index] = Collection::load(catalog, KINDS[index])?;
        deferred[index] = (0..catalog.record_count()).any(|position| {
            ProfileKind::parse(&catalog.document(position).kind).ok() == Some(KINDS[index])
                && catalog.is_selectable_record(position)
                && catalog.is_user_scope(position)
                && catalog.missing_parent(position).is_some()
        });
    }
    Ok(())
}

impl LoadedCatalog {
    /// The loaded collection of `kind`, which a selection copies before it adds project presets.
    pub(super) fn collection(&self, kind: ProfileKind) -> Result<&Collection, SliceError> {
        let collections = match self.collections.get() {
            Some(collections) => collections,
            None => {
                let loaded = [
                    Collection::load(&self.catalog, ProfileKind::Process)?,
                    Collection::load(&self.catalog, ProfileKind::Filament)?,
                    Collection::load(&self.catalog, ProfileKind::Machine)?,
                ];
                self.collections.get_or_init(|| loaded)
            }
        };
        Ok(&collections[kind as usize])
    }
}

/// `PresetBundle::load_presets` for `catalog_json` ahead of a project load, at startup
/// (GUI_App.cpp:3723) or after the configuration wizard (ConfigWizard.cpp:2597).
pub fn load_preset_bundle(catalog_json: &str) -> Result<(), SliceError> {
    loaded_catalog(catalog_json)?
        .collection(ProfileKind::Process)
        .map(drop)
}

/// `PresetBundle::load_presets` for the catalog handle already parsed by the UI: use the
/// handle's catalog, and on later imports append only the new user presets
/// (`PresetCollection::load_external_preset`) instead of reloading vendors.
pub fn load_preset_bundle_from_handle(
    handle: &PresetCatalogHandle,
    catalog_json: &str,
) -> Result<(), SliceError> {
    let source = handle.catalog();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let can_update = last.as_ref().is_some_and(|loaded| {
        loaded.source_handle == Some(handle.id())
            && loaded.catalog.same_vendors(source)
            && loaded.catalog.record_count() <= source.record_count()
    });
    if can_update {
        let mut old = last.take().expect("checked loaded catalog");
        if let Some(loaded) = Arc::get_mut(&mut old) {
            let start = loaded.catalog.record_count();
            let end = source.record_count();
            for position in start..end {
                loaded
                    .catalog
                    .push_import(source.document(position).clone())?;
            }
            append_imported_collections(loaded, start..end)?;
            loaded.json = catalog_json.to_owned();
            *last = Some(old);
            return Ok(());
        }
        *last = Some(old);
    }
    let loaded = LoadedCatalog {
        json: catalog_json.to_owned(),
        catalog: source.clone(),
        collections: OnceLock::new(),
        source_handle: Some(handle.id()),
        deferred: pending_imports(source),
    };
    loaded.collection(ProfileKind::Process)?;
    *last = Some(Arc::new(loaded));
    Ok(())
}
