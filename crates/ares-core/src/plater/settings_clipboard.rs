//! Process settings and height ranges copied between rows of the object list
//! (`ObjectList::Clipboard`, `GUI_ObjectList.hpp:120-138`;
//! `docs/architecture/2026-12-25-object-settings-clipboard.md`).

use std::collections::BTreeMap;

use super::PlaterSession;
use crate::options::collect_option_entries;
use crate::project::merged_layer_ranges;
use crate::{
    ConfigOverrides, LayerConfigRange, ProfileRequest, Project, ProjectObject, SliceError,
};

/// The settings and height ranges copied last; each stays until it is copied again.
#[derive(Clone, Debug, Default)]
pub struct SettingsClipboard {
    settings: BTreeMap<String, String>,
    ranges: Vec<LayerConfigRange>,
}

/// The region settings of the composed process preset, the ones a part can hold.
fn preset_values(project: &Project) -> Result<BTreeMap<String, String>, SliceError> {
    collect_option_entries(&project.settings().process.region)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))
}

impl PlaterSession {
    /// `ObjectList::copy_settings_to_clipboard` (`GUI_ObjectList.cpp:1367-1390`): the settings of
    /// the object, and those of `volume` over them.
    pub fn copy_settings(
        &self,
        object: usize,
        volume: Option<usize>,
        clipboard: &mut SettingsClipboard,
    ) -> Result<(), SliceError> {
        self.row(object, volume)?;
        clipboard.settings = self.project.model_settings(object, volume)?;
        Ok(())
    }

    /// `ObjectList::paste_settings_into_list` (`GUI_ObjectList.cpp:1401-1463`) on `(object, part)`
    /// rows, with the project's process settings under `overrides` as the edited preset.
    pub fn paste_settings(
        &mut self,
        targets: &[(usize, Option<usize>)],
        clipboard: &SettingsClipboard,
        overrides: &ConfigOverrides,
    ) -> Result<(), SliceError> {
        let preset = self.with_session_project(overrides, preset_values)?;
        self.paste_over(targets, clipboard, &preset)
    }

    /// [`Self::paste_settings`] with the selected process preset, composed as for a slice.
    pub fn paste_settings_with_profiles<'a>(
        &mut self,
        targets: &[(usize, Option<usize>)],
        clipboard: &SettingsClipboard,
        request: impl ProfileRequest<'a>,
    ) -> Result<(), SliceError> {
        let preset = self.with_profile_project(request, preset_values)?;
        self.paste_over(targets, clipboard, &preset)
    }

    fn paste_over(
        &mut self,
        targets: &[(usize, Option<usize>)],
        SettingsClipboard { settings, .. }: &SettingsClipboard,
        preset: &BTreeMap<String, String>,
    ) -> Result<(), SliceError> {
        for &(object, volume) in targets {
            self.row(object, volume)?;
        }
        let mut parent = None;
        for &(object, volume) in targets {
            let Some(volume) = volume else {
                self.project.replace_object_settings(object, settings)?;
                continue;
            };
            let own = self.project.model_settings(object, None)?;
            let inherited =
                |key: &String| own.get(key).or_else(|| preset.get(key)) == settings.get(key);
            let mut part: BTreeMap<_, _> = own
                .keys()
                .filter(|key| !inherited(key))
                .filter_map(|key| preset.get_key_value(key))
                .collect();
            // Native leaves the inherited settings out for the first part only.
            let first = parent.replace(object) != Some(object);
            part.extend(
                settings
                    .iter()
                    .filter(|(key, _)| !(first && inherited(key))),
            );
            self.project.replace_part_settings((object, volume), part)?;
            self.finish_parts_edit(object);
        }
        Ok(())
    }

    /// `ObjectList::copy_layers_to_clipboard` (`GUI_ObjectList.cpp:1309-1335`): every range of the
    /// object, or those with `limits` added to the copied ones.
    pub fn copy_layer_ranges(
        &self,
        object: usize,
        limits: Option<&[[f64; 2]]>,
        clipboard: &mut SettingsClipboard,
    ) -> Result<(), SliceError> {
        let ranges = self.row(object, None)?.layer_config_ranges();
        clipboard.ranges = match limits {
            None => ranges.to_vec(),
            Some(limits) => {
                let selected = ranges
                    .iter()
                    .filter(|range| limits.contains(&[range.min_z(), range.max_z()]));
                merged_layer_ranges(clipboard.ranges.iter().chain(selected).cloned())
            }
        };
        Ok(())
    }

    /// `ObjectList::paste_layers_into_list` (`GUI_ObjectList.cpp:1337-1365`): a range that the
    /// object has with the same limits stays as it is.
    pub fn paste_layer_ranges(
        &mut self,
        object: usize,
        clipboard: &SettingsClipboard,
    ) -> Result<(), SliceError> {
        let own = self.row(object, None)?.layer_config_ranges();
        if clipboard.ranges.is_empty() {
            return Ok(());
        }
        let ranges = merged_layer_ranges(clipboard.ranges.iter().chain(own).cloned());
        self.project.set_layer_config_ranges(object, ranges);
        self.changed_parts(object);
        Ok(())
    }

    /// The object at `object`, which has the part `volume`.
    fn row(&self, object: usize, volume: Option<usize>) -> Result<&ProjectObject, SliceError> {
        self.project
            .objects()
            .get(object)
            .filter(|item| volume.is_none_or(|volume| volume < item.volumes().len()))
            .ok_or_else(|| {
                SliceError::InvalidInput(match volume {
                    None => format!("there is no object {object}"),
                    Some(volume) => format!("there is no part {volume} of object {object}"),
                })
            })
    }
}
