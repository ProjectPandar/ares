//! `ObjectList::copy_settings_to_clipboard` / `paste_settings_into_list`
//! (`GUI_ObjectList.cpp:1398-1494`): the application's process-settings clipboard.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProcessSettingsKind {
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

    fn object(self) -> usize {
        match self {
            Self::Object { object } | Self::Volume { object, .. } | Self::Layer { object, .. } => {
                object
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessSettingsClipboard {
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

impl Project {
    pub(crate) fn global_process_tokens(&self) -> Result<BTreeMap<String, String>, SliceError> {
        let entries = collect_config_entries_tolerant(self.settings())
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Ok(entries
            .into_iter()
            .filter(|entry| is_print_option(&entry.key))
            .map(|entry| (entry.key, entry.token))
            .collect())
    }
}

fn target_global_keys(
    target_object: &BTreeMap<String, String>,
    global: &BTreeMap<String, String>,
    clipboard: &BTreeMap<String, String>,
) -> (Vec<String>, BTreeSet<String>) {
    let equals: BTreeSet<String> = clipboard
        .keys()
        .filter(|key| target_object.get(*key).or_else(|| global.get(*key)) == clipboard.get(*key))
        .cloned()
        .collect();
    let global_keys = target_object
        .keys()
        .filter(|key| !equals.contains(*key))
        .cloned()
        .collect();
    (global_keys, equals)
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

struct PasteContext<'a> {
    clipboard: &'a BTreeMap<String, String>,
    global: &'a BTreeMap<String, String>,
    global_keys: Option<Vec<String>>,
    equals: Option<BTreeSet<String>>,
}

impl PasteContext<'_> {
    fn ensure_global_keys(&mut self, project: &Project, object: usize) -> bool {
        let first = self.global_keys.is_none();
        if first {
            let target_object = project.object_settings_tokens(object);
            let (global_keys, equals) =
                target_global_keys(&target_object, self.global, self.clipboard);
            self.global_keys = Some(global_keys);
            self.equals = Some(equals);
        }
        first
    }

    fn clipboard_keys(&self, filter_equals: bool) -> Vec<String> {
        self.clipboard
            .keys()
            .filter(|key| {
                !(filter_equals
                    && self
                        .equals
                        .as_ref()
                        .is_some_and(|equals| equals.contains(*key)))
            })
            .cloned()
            .collect()
    }

    fn global_keys(&self) -> &[String] {
        self.global_keys.as_deref().unwrap_or(&[])
    }
}

fn paste_volume(
    project: &mut Project,
    object: usize,
    volume: usize,
    context: &mut PasteContext<'_>,
) -> Result<(), SliceError> {
    if volume >= project.objects[object].volumes.len() {
        return Err(SliceError::InvalidInput("no model volume".into()));
    }
    let first = context.ensure_global_keys(project, object);
    let keys = context.clipboard_keys(first);
    let global_keys = context.global_keys().to_vec();
    let target = &mut project.objects[object].volumes[volume];
    target.clear_config_tokens();
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, Some(value));
        },
        context.global,
        &global_keys,
        false,
    );
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, Some(value));
        },
        context.clipboard,
        &keys,
        true,
    );
    Ok(())
}

fn paste_layer(
    project: &mut Project,
    object: usize,
    range: (f64, f64),
    context: &mut PasteContext<'_>,
) -> Result<(), SliceError> {
    let Some(index) = project.objects[object]
        .layer_config_ranges
        .iter()
        .position(|item| item.min_z() == range.0 && item.max_z() == range.1)
    else {
        return Err(SliceError::InvalidInput("no height range".into()));
    };
    let first = context.ensure_global_keys(project, object);
    let keys = context.clipboard_keys(first);
    let global_keys = context.global_keys().to_vec();
    let target: &mut LayerConfigRange = &mut project.objects[object].layer_config_ranges[index];
    target.clear_all_options();
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, value);
        },
        context.global,
        &global_keys,
        false,
    );
    apply_tokens(
        &mut |key, value| {
            let _ = target.set_option(key, value);
        },
        context.clipboard,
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
        global: &BTreeMap<String, String>,
    ) -> Result<bool, SliceError> {
        if targets.is_empty() || targets[0].kind() != clipboard.kind {
            return Ok(false);
        }
        let mut context = PasteContext {
            clipboard: &clipboard.options,
            global,
            global_keys: None,
            equals: None,
        };
        for &target in targets {
            let object = target.object();
            if object >= self.objects.len() {
                return Err(SliceError::InvalidInput(format!("no object {object}")));
            }
            match target {
                ProcessSettingsTarget::Object { object } => {
                    paste_object(self, object, context.clipboard);
                }
                ProcessSettingsTarget::Volume { object, volume } => {
                    paste_volume(self, object, volume, &mut context)?;
                }
                ProcessSettingsTarget::Layer { object, range } => {
                    paste_layer(self, object, range, &mut context)?;
                }
            }
        }
        Ok(true)
    }
}
