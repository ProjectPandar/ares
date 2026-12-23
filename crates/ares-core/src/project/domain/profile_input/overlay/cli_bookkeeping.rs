use crate::project::raw_settings::RawConfigValue;

use super::FilamentSlots;

/// One slot of the `different_settings_to_system` vector
/// (`OrcaSlicer.cpp:2838,:2978,:3161`). Slot 0 accumulates the machine-switch
/// `compatible_printers` marker before CLI overrides and mapped tower edits.
pub(super) struct DifferentSettingsContext<'a> {
    pub(super) embedded: Option<&'a RawConfigValue>,
    pub(super) len: usize,
    pub(super) slots: FilamentSlots<'a>,
    pub(super) loaded_kinds: (bool, bool),
    pub(super) switch_compatible_printers: bool,
    pub(super) loaded_process: Option<&'a str>,
    pub(super) machine_different: Option<&'a str>,
    pub(super) filament_different: &'a [String],
}

impl DifferentSettingsContext<'_> {
    pub(super) fn entry(&self) -> (String, RawConfigValue) {
        (
            "different_settings_to_system".to_owned(),
            RawConfigValue::List((0..self.len).map(|index| self.slot(index)).collect()),
        )
    }

    fn slot(&self, index: usize) -> RawConfigValue {
        let (has_process, has_machine) = self.loaded_kinds;
        if index == 0 {
            let existing = if has_process {
                self.loaded_process.unwrap_or_default()
            } else {
                self.embedded
                    .and_then(|value| value.element(0))
                    .and_then(|value| match value {
                        RawConfigValue::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .unwrap_or("")
            };
            let mut keys: Vec<String> = existing
                .split(';')
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect();
            if self.switch_compatible_printers
                && !keys.iter().any(|key| key == "compatible_printers")
            {
                keys.push("compatible_printers".to_owned());
            }
            return RawConfigValue::Text(keys.join(";"));
        }
        if index == self.len - 1 {
            if has_machine {
                return RawConfigValue::Text(self.machine_different.unwrap_or_default().to_owned());
            }
        } else if let Some(source) = self.slots.source(index - 1) {
            return RawConfigValue::Text(
                self.filament_different
                    .get(source)
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        self.embedded
            .and_then(|value| value.element(index))
            .cloned()
            .unwrap_or_else(|| RawConfigValue::Text(String::new()))
    }
}

/// One slot of a `compatible_*_expression_group` vector
/// (`OrcaSlicer.cpp:3259-3271`).
pub(super) fn expression_group_slot(
    group: &RawConfigValue,
    embedded: Option<&RawConfigValue>,
    index: usize,
    offset: usize,
    slots: FilamentSlots<'_>,
) -> RawConfigValue {
    if let Some(source) = index
        .checked_sub(offset)
        .and_then(|slot| slots.source(slot))
        && let Some(value) = group.element(source + offset)
    {
        return value.clone();
    }
    embedded
        .and_then(|value| value.element(index))
        .cloned()
        .unwrap_or_else(|| RawConfigValue::Text(String::new()))
}
