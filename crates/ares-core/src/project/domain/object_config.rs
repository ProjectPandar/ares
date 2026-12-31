//! The object tab's edits of a model object's config (`TabPrintModel`, Tab.cpp:3927-4055).

use std::collections::BTreeMap;

use super::{Project, ProjectObject};
use crate::SliceError;
use crate::options::deserialize_object_model_field;
use crate::options::object_accepts;
use crate::profiles::is_print_option;
use crate::project::model_settings::Metadata;

impl Project {
    /// Sets (`Some`) or erases (`None`) one key of an object's config, as the object tab's field
    /// and its back-to-system arrow do (`TabPrintModel::on_value_change`, Tab.cpp:3977-4055).
    pub(crate) fn set_object_option(
        &mut self,
        object: usize,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        // The tab only edits its own keys (`has_key`, Tab.cpp:3993-3994): the print options
        // among the object and region config keys (Tab.cpp:3761-3768, 4309-4310).
        if !object_accepts(key) {
            return Err(not_an_object_option(key));
        }
        self.objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?
            .set_option(key, value)
    }

    /// Erases every key of the object tab the object holds (`reset_model_config`,
    /// Tab.cpp:3927-3940).
    pub(crate) fn reset_object_options(&mut self, object: usize) -> Result<(), SliceError> {
        let keys = self.object_options(object);
        let object = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        // `intersect(m_keys, config.second->keys())` (Tab.cpp:3932): keys outside the tab stay.
        for key in keys.keys() {
            object.erase_option(key);
        }
        Ok(())
    }

    /// Every print option the object holds (`ModelObject::config`), also one the object tab does not show.
    pub fn object_config(&self, object: usize) -> BTreeMap<String, String> {
        self.object_metadata(object)
            .into_iter()
            .filter(|item| is_print_option(&item.key))
            .map(|Metadata { key, value }| (key, value))
            .collect()
    }

    /// Writes one print option of the object (`ModelConfig::set_key_value`), also one the object tab does not show.
    pub(crate) fn set_object_config(
        &mut self,
        object: usize,
        key: &str,
        value: &str,
    ) -> Result<(), SliceError> {
        self.objects[object].set_option(key, Some(value))
    }

    /// The object tab's keys the object holds, with their values (`TabPrintModel::m_all_keys`).
    pub fn object_options(&self, object: usize) -> BTreeMap<String, String> {
        let mut options = self.object_config(object);
        options.retain(|key, _| object_accepts(key));
        options
    }

    /// The object's config as saved: the loaded metadata with the plater's edits replacing their
    /// keys in place, then the keys new to the object.
    pub(crate) fn object_metadata(&self, object: usize) -> Vec<Metadata> {
        let object = &self.objects[object];
        let loaded = self
            .documents
            .model_settings
            .objects
            .iter()
            .find(|settings| settings.id == object.id())
            .map_or(&[][..], |settings| &settings.options);
        let mut metadata: Vec<Metadata> = loaded
            .iter()
            .filter_map(|item| match object.config_edits.get(&item.key) {
                None => Some(item.clone()),
                Some(edited) => edited.as_ref().map(|value| Metadata {
                    key: item.key.clone(),
                    value: serialized_option_text(&item.key, value),
                }),
            })
            .collect();
        metadata.extend(object.config_edits.iter().filter_map(|(key, value)| {
            let value = value.as_ref()?;
            (!loaded.iter().any(|item| &item.key == key)).then(|| Metadata {
                key: key.clone(),
                value: serialized_option_text(key, value),
            })
        }));
        metadata
    }
}

/// The memory keeps the caller's full value; the saved metadata and the
/// object-tab view carry `ConfigOption::serialize()`'s six significant digits.
fn serialized_option_text(key: &str, value: &str) -> String {
    let Ok(decoded) = crate::options::decode_config_value_by_key(key, value) else {
        return value.to_owned();
    };
    crate::options::encode_config_value_by_key(key, &decoded).unwrap_or_else(|_| value.to_owned())
}

impl ProjectObject {
    /// Applies one config edit to the typed overrides and records it for the save and the slice.
    pub(in crate::project) fn set_option(
        &mut self,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        match value {
            // `apply_only(*m_config, {opt_key})` (Tab.cpp:4031-4033): the key is written even
            // when its value equals the inherited one.
            Some(text) => {
                let (key, text) = deserialize_object_model_field(
                    key.to_owned(),
                    text.to_owned(),
                    &mut self.object_overrides,
                    &mut self.region_overrides,
                    None,
                )?
                .ok_or_else(|| not_an_object_option(key))?;
                self.config_edits.insert(key, Some(text));
            }
            // `config.second->erase(opt_key)` (Tab.cpp:4010-4012).
            None if self.erase_option(key) => {}
            None => return Err(not_an_object_option(key)),
        }
        Ok(())
    }

    /// Erases a key the object or region overrides own; false for any other key.
    fn erase_option(&mut self, key: &str) -> bool {
        let owned = self.object_overrides.erase_known_field(key)
            || self.region_overrides.erase_known_field(key);
        if owned {
            self.config_edits.insert(key.to_owned(), None);
        }
        owned
    }
}

fn not_an_object_option(key: &str) -> SliceError {
    SliceError::InvalidInput(format!("{key} is not an object option"))
}
