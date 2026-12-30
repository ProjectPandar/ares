//! The part tab's edits of a model volume's config (`TabPrintPart`, Tab.cpp:4350-4360).

use std::collections::BTreeMap;

use crate::SliceError;
use crate::options::deserialize_region_model_field;
use crate::options::part_accepts;
use crate::project::model_settings::Metadata;

use super::Project;

impl Project {
    /// Sets (`Some`) or erases (`None`) one key of a model volume's config.
    pub(crate) fn set_volume_option(
        &mut self,
        object: usize,
        volume: usize,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        if !part_accepts(key) {
            return Err(not_a_part_option(key));
        }
        self.objects
            .get_mut(object)
            .and_then(|object| object.volumes.get_mut(volume))
            .ok_or_else(|| SliceError::InvalidInput("no model volume".into()))?
            .set_option(key, value)
    }

    /// Erases every part tab key the volume holds (`TabPrintModel::reset_model_config`).
    pub(crate) fn reset_volume_options(
        &mut self,
        object: usize,
        volume: usize,
    ) -> Result<(), SliceError> {
        let volume = self
            .objects
            .get_mut(object)
            .and_then(|object| object.volumes.get_mut(volume))
            .ok_or_else(|| SliceError::InvalidInput("no model volume".into()))?;
        let keys: Vec<String> = volume.part_options()?.keys().cloned().collect();
        for key in &keys {
            volume.set_option(key, None)?;
        }
        Ok(())
    }

    /// The part tab's keys the volume holds, with their serialized values.
    pub fn volume_options(&self, object: usize, volume: usize) -> BTreeMap<String, String> {
        self.objects
            .get(object)
            .and_then(|object| object.volumes.get(volume))
            .and_then(|volume| volume.part_options().ok())
            .unwrap_or_default()
    }

    /// {@link volume_options} for a volume by model volume id.
    pub fn volume_options_for_id(&self, object: usize, volume_id: u32) -> BTreeMap<String, String> {
        let Some(volume) = self.objects.get(object).and_then(|object| {
            object
                .volumes
                .iter()
                .position(|volume| volume.id() == volume_id)
        }) else {
            return BTreeMap::new();
        };
        self.volume_options(object, volume)
    }
}

impl super::ProjectVolume {
    pub(super) fn part_options(&self) -> Result<BTreeMap<String, String>, SliceError> {
        let mut options = self.region_overrides.serialized_options()?;
        options.extend(
            self.other_options
                .iter()
                .map(|entry| (entry.key.clone(), entry.value.clone())),
        );
        options.retain(|key, _| part_accepts(key));
        Ok(options)
    }

    fn set_other_option(&mut self, key: String, value: String) {
        if let Some(existing) = self.other_options.iter_mut().find(|entry| entry.key == key) {
            existing.value = value;
        } else {
            self.other_options.push(Metadata { key, value });
        }
    }

    pub(in crate::project) fn set_option(
        &mut self,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        match value {
            Some(text) => {
                self.other_options.retain(|entry| entry.key != key);
                let unassigned = deserialize_region_model_field(
                    key.to_owned(),
                    text.to_owned(),
                    &mut self.region_overrides,
                    None,
                )?;
                if let Some((target, value)) = unassigned {
                    self.set_other_option(target, value);
                }
                self.config_edits
                    .insert(key.to_owned(), Some(text.to_owned()));
            }
            None => {
                let owned = self.region_overrides.erase_known_field(key) || {
                    let before = self.other_options.len();
                    self.other_options.retain(|entry| entry.key != key);
                    self.other_options.len() != before
                };
                if !owned {
                    return Err(not_a_part_option(key));
                }
                self.config_edits.insert(key.to_owned(), None);
            }
        }
        Ok(())
    }
}

fn not_a_part_option(key: &str) -> SliceError {
    SliceError::InvalidInput(format!("{key} is not a part option"))
}
