//! Writing the overrides into the raw project settings.
use super::{ConfigOverrides, dirty_columns, is_scalar};
use crate::{
    SliceError,
    options::registry::option_definition,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

const FILAMENT_COLOUR: &str = "filament_colour";

impl ConfigOverrides {
    /// The values written over the settings as they are. The command line's
    /// `filament_colour` is not one of them: `OrcaSlicer.cpp:3871-3873` takes it
    /// out of `m_extra_config`, and [`Self::apply`] merges it.
    pub(crate) fn raw_entries(&self) -> impl Iterator<Item = (&String, RawConfigValue)> {
        self.values
            .iter()
            .filter(|(key, _)| {
                *key != FILAMENT_COLOUR || !self.cli_print_option_keys.contains(*key)
            })
            .map(|(key, override_value)| {
                let tokens = &override_value.tokens;
                let definition = option_definition(key);
                let value = if definition.is_none_or(|definition| is_scalar(definition.kind)) {
                    RawConfigValue::Text(tokens[0].clone())
                } else {
                    RawConfigValue::List(
                        tokens
                            .iter()
                            .map(|token| RawConfigValue::Text(token.clone()))
                            .collect(),
                    )
                };
                (key, value)
            })
    }

    /// Applies the overrides onto the raw project-settings view
    /// (`ConfigBase::apply_only`, `Config.cpp:461`: later values win).
    pub(crate) fn apply(&self, raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
        if self.cli_print_option_keys.contains(FILAMENT_COLOUR) {
            raw.merge_filament_colours(&self.values[FILAMENT_COLOUR].tokens)?;
        }
        let mut changed = Vec::new();
        for (key, value) in self.raw_entries() {
            if !dirty_columns::same_value(key, raw.get(key), &value)? {
                changed.push(key.as_str());
            }
            raw.insert(key.clone(), value);
        }
        dirty_columns::record_changed(raw, &changed)?;
        if let Some(technology) = self.printer_technology_state {
            let token = if technology == 0 { "FFF" } else { "SLA" };
            raw.insert(
                "printer_technology".to_owned(),
                RawConfigValue::Text(token.to_owned()),
            );
        }
        Ok(())
    }
}

impl ConfigOverrides {
    /// Apply named preset drafts to a project-settings raw map before project
    /// preset refresh: filament edits touch only the slots whose
    /// `filament_settings_id` names the edited preset.
    pub(crate) fn apply_preset_edits(
        &self,
        raw: &mut ProjectSettingsRaw,
    ) -> Result<(), SliceError> {
        if self.preset_edits.is_empty() {
            return Ok(());
        }
        let strings_of = |value: Option<&RawConfigValue>| -> Vec<String> {
            match value {
                Some(RawConfigValue::List(values)) => values
                    .iter()
                    .map(|value| value.token().unwrap_or_default())
                    .collect(),
                Some(value) => value.token().into_iter().collect(),
                None => Vec::new(),
            }
        };
        for edit in &self.preset_edits {
            let entries: Vec<(String, RawConfigValue)> = edit
                .overrides
                .raw_entries()
                .map(|(key, value)| (key.clone(), value))
                .collect();
            let target_slots: Option<Vec<usize>> = match edit.kind {
                crate::ProfileKind::Filament => {
                    let names = strings_of(raw.get("filament_settings_id"));
                    let slots: Vec<usize> = names
                        .iter()
                        .enumerate()
                        .filter(|(_, name)| *name == &edit.name)
                        .map(|(index, _)| index)
                        .collect();
                    if slots.is_empty() {
                        continue;
                    }
                    Some(slots)
                }
                crate::ProfileKind::Process => {
                    let names = strings_of(raw.get("print_settings_id"));
                    if names.first().is_some_and(|name| name != &edit.name) {
                        continue;
                    }
                    None
                }
                crate::ProfileKind::Machine => {
                    let names = strings_of(raw.get("printer_settings_id"));
                    if names.first().is_some_and(|name| name != &edit.name) {
                        continue;
                    }
                    None
                }
            };
            for (key, value) in entries {
                let Some(slots) = target_slots.as_ref() else {
                    raw.insert(key, value);
                    continue;
                };
                let slot_value = match &value {
                    RawConfigValue::List(values) => values
                        .first()
                        .cloned()
                        .unwrap_or(RawConfigValue::Text(String::new())),
                    value => value.clone(),
                };
                let existing = raw.get(&key).cloned();
                match existing {
                    Some(RawConfigValue::List(mut values)) => {
                        let needed = slots.iter().copied().max().unwrap_or(0) + 1;
                        if values.len() < needed {
                            values.resize(needed, RawConfigValue::Text(String::new()));
                        }
                        for slot in slots {
                            values[*slot] = slot_value.clone();
                        }
                        raw.insert(key, RawConfigValue::List(values));
                    }
                    None => {
                        let len = raw
                            .get("filament_settings_id")
                            .map(|value| strings_of(Some(value)).len())
                            .unwrap_or(0);
                        if len > 1 {
                            let mut values = vec![RawConfigValue::Text(String::new()); len];
                            for slot in slots {
                                values[*slot] = slot_value.clone();
                            }
                            raw.insert(key, RawConfigValue::List(values));
                        } else {
                            raw.insert(key, slot_value);
                        }
                    }
                    Some(existing) => {
                        if slots.first() == Some(&0) || raw.get("filament_settings_id").is_none() {
                            raw.insert(key, slot_value);
                        } else {
                            raw.insert(key, existing);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
