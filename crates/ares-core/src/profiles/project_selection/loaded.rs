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
    pub(crate) catalog: Arc<Catalog>,
    collections: OnceLock<[Collection; 3]>,
}

/// The last catalog loaded, so a session loads and pads its catalog once.
static LAST: Mutex<Option<Arc<LoadedCatalog>>> = Mutex::new(None);

/// The loaded catalog of `json`: the last one when `json` is unchanged.
pub(crate) fn loaded_catalog(json: &str) -> Result<Arc<LoadedCatalog>, SliceError> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(loaded) = last.as_ref().filter(|loaded| loaded.json == json) {
        return Ok(Arc::clone(loaded));
    }
    if let Some(old) = last.as_ref()
        && let Some(reused) = Catalog::with_added_imports(&old.json, json, &old.catalog)
    {
        let catalog = reused?;
        let loaded = Arc::new(LoadedCatalog {
            json: json.to_owned(),
            catalog: Arc::new(catalog),
            collections: OnceLock::new(),
        });
        *last = Some(Arc::clone(&loaded));
        return Ok(loaded);
    }
    let loaded = Arc::new(LoadedCatalog {
        json: json.to_owned(),
        catalog: Arc::new(Catalog::from_json(json)?),
        collections: OnceLock::new(),
    });
    *last = Some(Arc::clone(&loaded));
    Ok(loaded)
}

impl LoadedCatalog {
    pub(super) fn collection(&self, kind: ProfileKind) -> Result<&Collection, SliceError> {
        Ok(&self.collections()?[kind as usize])
    }

    /// The loaded collections by `ProfileKind`, which a selection copies before it adds project presets.
    pub(super) fn collections(&self) -> Result<&[Collection; 3], SliceError> {
        Ok(match self.collections.get() {
            Some(collections) => collections,
            None => {
                let loaded = [
                    Collection::load(&self.catalog, ProfileKind::Process)?,
                    Collection::load(&self.catalog, ProfileKind::Filament)?,
                    Collection::load(&self.catalog, ProfileKind::Machine)?,
                ];
                self.collections.get_or_init(|| loaded)
            }
        })
    }
}

fn apply_changes(
    collections: &mut [Collection; 3],
    catalog: &Catalog,
    changes: &[(ProfileKind, String, bool)],
) -> Result<(), SliceError> {
    for (kind, name, removed) in changes {
        collections[*kind as usize].apply_catalog_change(catalog, *kind, name, *removed)?;
    }
    Ok(())
}

/// `PresetBundle::load_presets` for `catalog_json` ahead of a project load, at startup
/// (GUI_App.cpp:3723) or after the configuration wizard (ConfigWizard.cpp:2597).
pub fn load_preset_bundle(catalog_json: &str) -> Result<(), SliceError> {
    loaded_catalog(catalog_json)?.collections().map(drop)
}

/// Fills the loaded bundle from a catalog that was already parsed from `catalog_json`.
pub(crate) fn load_preset_bundle_catalog(
    catalog_json: &str,
    catalog: Arc<Catalog>,
) -> Result<(), SliceError> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(loaded) = last.as_ref().filter(|loaded| loaded.json == catalog_json) {
        let loaded = Arc::clone(loaded);
        drop(last);
        return loaded.collections().map(drop);
    }
    let loaded = Arc::new(LoadedCatalog {
        json: catalog_json.to_owned(),
        catalog,
        collections: OnceLock::new(),
    });
    *last = Some(Arc::clone(&loaded));
    drop(last);
    loaded.collections().map(drop)
}

impl PresetCatalogHandle {
    /// Whether `json` is the text of the catalog currently loaded in `LAST`.
    pub fn loaded_bundle_is(&self, json: &str) -> bool {
        LAST.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|loaded| loaded.json == json)
    }

    /// Updates the cached loaded collections with the handle's parsed catalog instead
    /// of rebuilding every vendor preset from JSON. Only the bundle of the text
    /// loaded BEFORE the change may be extended.
    pub fn refresh_loaded_bundle(
        &self,
        json: &str,
        loaded_before: bool,
        changes: &[(ProfileKind, String, bool)],
    ) -> Result<(), SliceError> {
        if !loaded_before {
            return Ok(());
        }
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = self.catalog_arc();
        let updated = match last.as_ref() {
            Some(old) if old.json == json => return Ok(()),
            Some(old) => match old.collections.get() {
                Some(collections) => {
                    let mut next = collections.clone();
                    apply_changes(&mut next, &snapshot, changes)?;
                    Some(next)
                }
                None => None,
            },
            None => None,
        };
        let collections = match updated {
            Some(array) => {
                let collections = OnceLock::new();
                let _ = collections.set(array);
                collections
            }
            None => OnceLock::new(),
        };
        *last = Some(Arc::new(LoadedCatalog {
            json: json.to_owned(),
            catalog: snapshot,
            collections,
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::project_selection::collection::Collection;
    use serde_json::json;

    fn catalog(profiles: serde_json::Value) -> String {
        json!({"vendors": [], "imports": [{"profiles": profiles}]}).to_string()
    }

    #[test]
    fn updated_loaded_bundle_matches_fresh_load() {
        let base = catalog(json!([
            {"type": "process", "name": "Base", "print_settings_id": "Base", "version": "2.5.5.0", "from": "User"},
            {"type": "process", "name": "Change", "print_settings_id": "Change", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"},
            {"type": "process", "name": "Parent", "print_settings_id": "Parent", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"}
        ]));
        load_preset_bundle(&base).unwrap();
        let next = catalog(json!([
            {"type": "process", "name": "Change", "print_settings_id": "Change", "version": "2.5.5.0", "from": "User", "layer_height": "0.3"},
            {"type": "process", "name": "Parent", "print_settings_id": "Parent", "version": "2.5.5.0", "from": "User", "layer_height": "0.3"},
            {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User", "inherits": "Parent"},
            {"type": "process", "name": "Added", "print_settings_id": "Added", "version": "2.5.5.0", "from": "User"}
        ]));
        let handle = PresetCatalogHandle::from_json(&next).unwrap();
        let loaded_before = handle.loaded_bundle_is(&base);
        assert!(loaded_before);
        handle
            .refresh_loaded_bundle(
                &next,
                loaded_before,
                &[
                    (ProfileKind::Process, "Base".to_owned(), true),
                    (ProfileKind::Process, "Change".to_owned(), false),
                    (ProfileKind::Process, "Parent".to_owned(), false),
                    (ProfileKind::Process, "Child".to_owned(), false),
                    (ProfileKind::Process, "Added".to_owned(), false),
                ],
            )
            .unwrap();
        let loaded = loaded_catalog(&next).unwrap();
        let fresh_catalog = Catalog::from_json(&next).unwrap();
        for kind in [
            ProfileKind::Process,
            ProfileKind::Filament,
            ProfileKind::Machine,
        ] {
            let updated =
                serde_json::to_value(loaded.collection(kind).unwrap().records.as_slice()).unwrap();
            let fresh = serde_json::to_value(
                Collection::load(&fresh_catalog, kind)
                    .unwrap()
                    .records
                    .as_slice(),
            )
            .unwrap();
            assert_eq!(updated, fresh, "{kind:?}");
        }
    }
    fn assert_matches_fresh(json: &str) {
        let loaded = loaded_catalog(json).unwrap();
        let fresh_catalog = Catalog::from_json(json).unwrap();
        for kind in [
            ProfileKind::Process,
            ProfileKind::Filament,
            ProfileKind::Machine,
        ] {
            let fresh = Collection::load(&fresh_catalog, kind).unwrap();
            assert!(loaded.collection(kind).unwrap().matches(&fresh), "{kind:?}");
        }
    }

    fn vendor_b() -> serde_json::Value {
        json!({
            "id": "B",
            "index": {
                "name": "B",
                "machine_model_list": [{"name": "Model B", "sub_path": "model.json"}],
                "machine_list": [{"sub_path": "machine.json"}],
                "process_list": [{"sub_path": "process.json"}],
                "filament_list": [{"sub_path": "filament.json"}]
            },
            "files": {
                "model.json": {"name": "Model B", "nozzle_diameter": "0.4"},
                "machine.json": {"type": "machine", "name": "Printer B", "from": "system", "instantiation": "true", "printer_model": "Model B", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]},
                "process.json": {"type": "process", "name": "Vendor Process", "from": "system", "instantiation": "true", "layer_height": "0.2"},
                "filament.json": {"type": "filament", "name": "Vendor Filament", "from": "system", "instantiation": "true", "filament_type": ["PLA"]}
            }
        })
    }

    #[test]
    fn user_preset_inheriting_system_maps_variant_slots() {
        let vendor = json!({
            "id": "B",
            "index": {
                "name": "B",
                "process_list": [{"name": "Parent", "sub_path": "parent.json"}]
            },
            "files": {
                "parent.json": {
                    "type": "process", "name": "Parent", "print_settings_id": "Parent",
                    "version": "2.5.5.0", "from": "system", "instantiation": "true",
                    "print_extruder_variant": ["0.4", "0.6"],
                    "print_extruder_id": [1, 1],
                    "outer_wall_speed": ["30", "40"]
                }
            }
        });
        let json = json!({
            "vendors": [vendor],
            "imports": [{"profiles": [{
                "type": "process", "name": "Child", "print_settings_id": "Child",
                "version": "2.5.5.0", "from": "User", "inherits": "Parent",
                "print_extruder_variant": ["0.6"],
                "print_extruder_id": [1],
                "outer_wall_speed": ["50"]
            }]}]
        })
        .to_string();
        let loaded = loaded_catalog(&json).unwrap();
        let collection = loaded.collection(ProfileKind::Process).unwrap();
        let child = collection
            .records
            .iter()
            .find(|record| record.name == "Child")
            .unwrap();
        assert_eq!(
            child.config.0.get("outer_wall_speed"),
            Some(&RawConfigValue::List(vec![
                RawConfigValue::Text("30".to_owned()),
                RawConfigValue::Text("50".to_owned()),
            ]))
        );
    }

    #[test]
    fn changed_import_content_is_loaded_fresh() {
        let vendor = vendor_b();
        let base = json!({"vendors": [vendor.clone()], "imports": [{"profiles": [{"type": "process", "name": "User", "print_settings_id": "User", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"}]}]}).to_string();
        loaded_catalog(&base).unwrap();
        let next = json!({"vendors": [vendor], "imports": [{"profiles": [{"type": "process", "name": "User", "print_settings_id": "User", "version": "2.5.5.0", "from": "User", "layer_height": "0.3"}]}]}).to_string();
        assert_matches_fresh(&next);
    }

    #[test]
    fn removed_import_is_not_kept() {
        let vendor = vendor_b();
        let base = json!({"vendors": [vendor.clone()], "imports": [{"profiles": [{"type": "process", "name": "User", "print_settings_id": "User", "version": "2.5.5.0", "from": "User"}]}]}).to_string();
        loaded_catalog(&base).unwrap();
        let next = json!({"vendors": [vendor], "imports": []}).to_string();
        assert_matches_fresh(&next);
    }

    #[test]
    fn added_import_child_of_installed_parent_is_loaded() {
        let vendor = vendor_b();
        let base = json!({"vendors": [vendor.clone()], "imports": []}).to_string();
        loaded_catalog(&base).unwrap();
        let next = json!({"vendors": [vendor], "imports": [{"profiles": [{"type": "process", "name": "User", "print_settings_id": "User", "version": "2.5.5.0", "from": "User", "inherits": "Vendor Process"}]}]}).to_string();
        assert_matches_fresh(&next);
    }

    #[test]
    fn refresh_does_not_extend_bundle_of_other_text() {
        let old = catalog(json!([
            {"type": "process", "name": "Old", "print_settings_id": "Old", "version": "2.5.5.0", "from": "User"}
        ]));
        load_preset_bundle(&old).unwrap();
        let vendor = vendor_b();
        let before = json!({"vendors": [vendor.clone()], "imports": []}).to_string();
        let added = json!({"type": "process", "name": "Added", "print_settings_id": "Added", "version": "2.5.5.0", "from": "User"}).to_string();
        let mut handle = PresetCatalogHandle::from_json(&before).unwrap();
        let loaded_before = handle.loaded_bundle_is(&before);
        assert!(!loaded_before);
        handle.add_import(added.as_bytes(), "Added.json").unwrap();
        let next = json!({"vendors": [vendor], "imports": [{"profiles": [{"type": "process", "name": "Added", "print_settings_id": "Added", "version": "2.5.5.0", "from": "User"}]}]}).to_string();
        handle
            .refresh_loaded_bundle(
                &next,
                loaded_before,
                &[(ProfileKind::Process, "Added".to_owned(), false)],
            )
            .unwrap();
        assert_matches_fresh(&next);
    }

    #[test]
    fn refresh_adds_child_when_parent_arrives_later() {
        let base = catalog(json!([
            {"type": "process", "name": "Base", "print_settings_id": "Base", "version": "2.5.5.0", "from": "User"}
        ]));
        load_preset_bundle(&base).unwrap();
        let child_first = catalog(json!([
            {"type": "process", "name": "Base", "print_settings_id": "Base", "version": "2.5.5.0", "from": "User"},
            {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User", "inherits": "Parent"}
        ]));
        let handle = PresetCatalogHandle::from_json(&child_first).unwrap();
        let loaded_before = handle.loaded_bundle_is(&base);
        assert!(loaded_before);
        handle
            .refresh_loaded_bundle(
                &child_first,
                loaded_before,
                &[(ProfileKind::Process, "Child".to_owned(), false)],
            )
            .unwrap();
        assert_matches_fresh(&child_first);
        let parent_second = catalog(json!([
            {"type": "process", "name": "Base", "print_settings_id": "Base", "version": "2.5.5.0", "from": "User"},
            {"type": "process", "name": "Parent", "print_settings_id": "Parent", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"},
            {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User", "inherits": "Parent"}
        ]));
        let handle = PresetCatalogHandle::from_json(&parent_second).unwrap();
        let loaded_before = handle.loaded_bundle_is(&child_first);
        assert!(loaded_before);
        handle
            .refresh_loaded_bundle(
                &parent_second,
                loaded_before,
                &[(ProfileKind::Process, "Parent".to_owned(), false)],
            )
            .unwrap();
        assert_matches_fresh(&parent_second);
    }
}
