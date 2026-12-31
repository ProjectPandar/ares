//! `ObjectList::copy_settings_to_clipboard` / `paste_settings_into_list`
//! (`GUI_ObjectList.cpp:1398-1494`): the application's process-settings clipboard.

use std::collections::{BTreeMap, BTreeSet};

use super::super::layer_config_ranges::LayerConfigRange;
use super::{Project, ProjectVolume};
use crate::SliceError;
use crate::options::{collect_config_entries_tolerant, part_accepts};
use crate::profiles::is_print_option;

/// One object/part/layer-range target of Copy/Paste Process Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProcessSettingsTarget {
    Object { object: usize },
    Volume { object: usize, volume: usize },
    Layer { object: usize, range: (f64, f64) },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProcessSettingsKind {
    Object,
    Volume,
    Layer,
}

impl ProcessSettingsTarget {
    pub(crate) fn kind(self) -> ProcessSettingsKind {
        match self {
            Self::Object { .. } => ProcessSettingsKind::Object,
            Self::Volume { .. } => ProcessSettingsKind::Volume,
            Self::Layer { .. } => ProcessSettingsKind::Layer,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ProcessSettingsClipboard {
    pub(crate) kind: ProcessSettingsKind,
    pub(crate) options: BTreeMap<String, String>,
}

impl ProjectVolume {
    pub(crate) fn all_config_tokens(&self) -> Result<BTreeMap<String, String>, SliceError> {
        let mut options = self
            .region_overrides
            .serialized_options()
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        for entry in &self.other_options {
            options.insert(entry.key.clone(), entry.value.clone());
        }
        Ok(options)
    }

    pub(crate) fn clear_config_tokens(&mut self) {
        let keys: Vec<String> = self
            .all_config_tokens()
            .unwrap_or_default()
            .into_keys()
            .filter(|key| key != "extruder")
            .collect();
        for key in keys {
            let _ = self.set_option(&key, None);
        }
    }
}

fn apply_tokens(
    target: &mut impl FnMut(&str, &str),
    source: &BTreeMap<String, String>,
    keys: &[String],
    part_only: bool,
) {
    for key in keys {
        if part_only && !part_accepts(key) {
            continue;
        }
        if let Some(value) = source.get(key) {
            target(key, value);
        }
    }
}

fn global_tokens(project: &Project) -> Result<BTreeMap<String, String>, SliceError> {
    let entries = collect_config_entries_tolerant(project.settings())
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    Ok(entries
        .into_iter()
        .filter(|entry| is_print_option(&entry.key))
        .map(|entry| (entry.key, entry.token))
        .collect())
}

fn target_global_keys(
    target_object: &BTreeMap<String, String>,
    global: &BTreeMap<String, String>,
    clipboard: &BTreeMap<String, String>,
) -> Vec<String> {
    let equals: BTreeSet<&String> = clipboard
        .keys()
        .filter(|key| target_object.get(*key).or_else(|| global.get(*key)) == clipboard.get(*key))
        .collect();
    target_object
        .keys()
        .filter(|key| !equals.contains(key))
        .cloned()
        .collect()
}

fn paste_object(project: &mut Project, object: usize, clipboard: &BTreeMap<String, String>) {
    let keys: Vec<String> = project.object_settings_tokens(object).into_keys().collect();
    for key in keys {
        let _ = project.objects[object].set_option(&key, None);
    }
    for (key, value) in clipboard {
        if key != "extruder" {
            let _ = project.objects[object].set_option(key, Some(value));
        }
    }
}

fn paste_volume(
    project: &mut Project,
    object: usize,
    volume: usize,
    clipboard: &BTreeMap<String, String>,
    global: &BTreeMap<String, String>,
    global_keys: &mut Option<Vec<String>>,
) -> Result<(), SliceError> {
    if volume >= project.objects[object].volumes.len() {
        return Err(SliceError::InvalidInput("no model volume".into()));
    }
    if global_keys.is_none() {
        let target_object = project.object_settings_tokens(object);
        *global_keys = Some(target_global_keys(&target_object, global, clipboard));
    }
    let keys: Vec<String> = clipboard.keys().cloned().collect();
    let target = &mut project.objects[object].volumes[volume];
    target.clear_config_tokens();
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, Some(value));
        },
        global,
        global_keys.as_deref().unwrap_or(&[]),
        false,
    );
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, Some(value));
        },
        clipboard,
        &keys,
        true,
    );
    Ok(())
}

fn paste_layer(
    project: &mut Project,
    object: usize,
    range: (f64, f64),
    clipboard: &BTreeMap<String, String>,
    global: &BTreeMap<String, String>,
    global_keys: &mut Option<Vec<String>>,
) -> Result<(), SliceError> {
    let Some(index) = project.objects[object]
        .layer_config_ranges
        .iter()
        .position(|item| item.min_z() == range.0 && item.max_z() == range.1)
    else {
        return Err(SliceError::InvalidInput("no height range".into()));
    };
    if global_keys.is_none() {
        let target_object = project.object_settings_tokens(object);
        *global_keys = Some(target_global_keys(&target_object, global, clipboard));
    }
    let keys: Vec<String> = clipboard.keys().cloned().collect();
    let target: &mut LayerConfigRange = &mut project.objects[object].layer_config_ranges[index];
    target.clear_all_options();
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, value);
        },
        global,
        global_keys.as_deref().unwrap_or(&[]),
        false,
    );
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, value);
        },
        clipboard,
        &keys,
        true,
    );
    Ok(())
}

impl Project {
    fn object_settings_tokens(&self, object: usize) -> BTreeMap<String, String> {
        self.object_config(object)
            .into_iter()
            .filter(|(key, _)| key != "extruder")
            .collect()
    }

    pub(crate) fn process_settings_copy(
        &self,
        target: ProcessSettingsTarget,
    ) -> Result<(ProcessSettingsKind, BTreeMap<String, String>), SliceError> {
        let kind = target.kind();
        let mut options = match target {
            ProcessSettingsTarget::Object { object } => {
                if object >= self.objects.len() {
                    return Err(SliceError::InvalidInput(format!("no object {object}")));
                }
                self.object_settings_tokens(object)
            }
            ProcessSettingsTarget::Volume { object, volume } => {
                if object >= self.objects.len() || volume >= self.objects[object].volumes.len() {
                    return Err(SliceError::InvalidInput("no model volume".into()));
                }
                let mut merged = self.object_settings_tokens(object);
                merged.extend(self.objects[object].volumes[volume].all_config_tokens()?);
                merged
            }
            ProcessSettingsTarget::Layer { object, range } => {
                let Some(object_item) = self.objects.get(object) else {
                    return Err(SliceError::InvalidInput(format!("no object {object}")));
                };
                let Some(range_item) = object_item
                    .layer_config_ranges
                    .iter()
                    .find(|item| item.min_z() == range.0 && item.max_z() == range.1)
                else {
                    return Err(SliceError::InvalidInput("no height range".into()));
                };
                let mut merged = self.object_settings_tokens(object);
                merged.extend(range_item.option_tokens()?);
                merged
            }
        };
        options.remove("extruder");
        Ok((kind, options))
    }

    pub(crate) fn process_settings_paste(
        &mut self,
        targets: &[ProcessSettingsTarget],
        clipboard: &ProcessSettingsClipboard,
    ) -> Result<bool, SliceError> {
        if targets.is_empty() || targets[0].kind() != clipboard.kind {
            return Ok(false);
        }
        let global = global_tokens(self)?;
        let mut global_keys = None;
        for &target in targets {
            match target {
                ProcessSettingsTarget::Object { object } => {
                    if object >= self.objects.len() {
                        return Err(SliceError::InvalidInput(format!("no object {object}")));
                    }
                    paste_object(self, object, &clipboard.options);
                }
                ProcessSettingsTarget::Volume { object, volume } => {
                    if object >= self.objects.len() {
                        return Err(SliceError::InvalidInput(format!("no object {object}")));
                    }
                    paste_volume(
                        self,
                        object,
                        volume,
                        &clipboard.options,
                        &global,
                        &mut global_keys,
                    )?;
                }
                ProcessSettingsTarget::Layer { object, range } => {
                    if object >= self.objects.len() {
                        return Err(SliceError::InvalidInput(format!("no object {object}")));
                    }
                    paste_layer(
                        self,
                        object,
                        range,
                        &clipboard.options,
                        &global,
                        &mut global_keys,
                    )?;
                }
            }
        }
        Ok(true)
    }
}
