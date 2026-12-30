use std::collections::BTreeMap;

use super::Project;
use crate::options::object_table::{object_table_key, part_table_key};
use crate::{
    FilamentTarget, OrcaInt, SliceError, object_accepts, part_accepts, plater::FilamentEdits,
};

impl Project {
    /// Object overrides plus table-only keys the typed object/region configs do not own.
    pub(crate) fn table_object_options(&self, object: usize) -> BTreeMap<String, String> {
        let mut options = self.object_options(object);
        let Some(item) = self.objects.get(object) else {
            return options;
        };
        for (key, value) in &item.config_edits {
            let Some(value) = value else {
                continue;
            };
            if !object_accepts(key) {
                options.insert(key.clone(), value.clone());
            }
        }
        options
    }

    /// Volume overrides plus table-only keys the typed region config does not own.
    pub(crate) fn table_volume_options(
        &self,
        object: usize,
        volume: usize,
    ) -> BTreeMap<String, String> {
        let mut options = self.volume_options(object, volume);
        if let Some(item) = self
            .objects
            .get(object)
            .and_then(|item| item.volumes.get(volume))
        {
            if let Ok(serialized) = item.region_overrides().serialized_options() {
                options.extend(serialized);
            }
            options.extend(
                item.other_options
                    .iter()
                    .map(|entry| (entry.key.clone(), entry.value.clone())),
            );
        }
        options
    }

    /// Sets or erases one table option, accepting the SettingsFactory keys beyond the typed
    /// object/region configs (`resolution`, `ironing_expansion`).
    pub(crate) fn set_table_option(
        &mut self,
        object: usize,
        volume: Option<usize>,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        match volume {
            None if object_accepts(key) => self.set_object_option(object, key, value),
            None => {
                if !object_table_key(key) {
                    return Err(SliceError::InvalidInput(format!(
                        "{key} is not an object table option"
                    )));
                }
                let item = self
                    .objects
                    .get_mut(object)
                    .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
                item.config_edits
                    .insert(key.to_owned(), value.map(str::to_owned));
                Ok(())
            }
            Some(volume) if part_accepts(key) => self.set_volume_option(object, volume, key, value),
            Some(volume) => {
                if !part_table_key(key) {
                    return Err(SliceError::InvalidInput(format!(
                        "{key} is not a part table option"
                    )));
                }
                let item = self
                    .objects
                    .get_mut(object)
                    .and_then(|item| item.volumes.get_mut(volume))
                    .ok_or_else(|| SliceError::InvalidInput("no model volume".into()))?;
                item.other_options.retain(|entry| entry.key != key);
                if let Some(value) = value {
                    item.other_options
                        .push(crate::project::model_settings::Metadata {
                            key: key.to_owned(),
                            value: value.to_owned(),
                        });
                }
                item.config_edits
                    .insert(key.to_owned(), value.map(str::to_owned));
                Ok(())
            }
        }
    }

    pub(crate) fn set_volume_name(
        &mut self,
        object: usize,
        volume: usize,
        name: String,
    ) -> Result<(), SliceError> {
        let volume = self
            .objects
            .get_mut(object)
            .and_then(|object| object.volumes.get_mut(volume))
            .ok_or_else(|| SliceError::InvalidInput("no model volume".into()))?;
        volume.name = name;
        Ok(())
    }

    /// `ObjectGridTable::update_filament_to_config` and `update_volume_values_from_object`
    /// (`GUI_ObjectTable.cpp:1467-1532`, `:1608-1616`): an object's slot is always stored and
    /// parts holding the same slot lose their override; a part stores a slot different from
    /// its object and erases it when equal (the object's missing/zero slot reads as 1).
    pub(crate) fn set_table_filament(
        &mut self,
        object: usize,
        volume: Option<usize>,
        slot: i32,
        edits: &mut FilamentEdits,
    ) -> Result<(), SliceError> {
        let Some(item) = self.objects.get_mut(object) else {
            return Err(SliceError::InvalidInput(format!("no object {object}")));
        };
        let object_id = item.id;
        if let Some(volume) = volume {
            let object_slot = item
                .region_overrides
                .extruder
                .map(|value| value.0)
                .filter(|&value| value != 0)
                .unwrap_or(1);
            let Some(volume) = item.volumes.get_mut(volume) else {
                return Err(SliceError::InvalidInput("no model volume".into()));
            };
            let target = FilamentTarget {
                object: object_id,
                volume: Some(volume.id),
            };
            if slot == object_slot {
                volume.region_overrides.extruder = None;
                edits.insert(target, None);
            } else {
                volume.region_overrides.extruder = Some(OrcaInt(slot));
                edits.insert(target, Some(slot));
            }
            return Ok(());
        }
        item.region_overrides.extruder = Some(OrcaInt(slot));
        edits.insert(
            FilamentTarget {
                object: object_id,
                volume: None,
            },
            Some(slot),
        );
        for volume in &mut item.volumes {
            if volume.region_overrides.extruder.map(|value| value.0) == Some(slot) {
                volume.region_overrides.extruder = None;
                edits.insert(
                    FilamentTarget {
                        object: object_id,
                        volume: Some(volume.id),
                    },
                    None,
                );
            }
        }
        Ok(())
    }
}
